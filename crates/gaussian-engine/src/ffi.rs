//! The C ABI. `include/gaussian_engine.h` is generated from this file.
//!
//! Scenes and rigs are numbers and may be used from any thread. A view is a pointer and
//! belongs to one thread at a time. Functions return a [`GaussianStatus`]; after a failure,
//! [`gaussian_last_error`] describes it.

use std::{
    cell::RefCell,
    ffi::{CString, c_char},
    fmt::Display,
    panic::{AssertUnwindSafe, catch_unwind},
    slice,
    sync::Arc,
};

use crate::{Frame, RegionError, RenderOutcome, Rig, Scene, View, registry::Registry, view::Lens};
use gaussian_core::{
    SourceAxes,
    glam::{Quat, Vec3, Vec4},
};
use gaussian_gnm::{Alignment, ParameterError, Region};
use gaussian_io::Format;
use gaussian_render::RenderError;

/// Changes when the ABI does. Callers compare it with their header.
pub const GAUSSIAN_ABI_VERSION: u32 = 6;

static SCENES: Registry<Scene> = Registry::new();
static RIGS: Registry<Rig> = Registry::new();

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::default();
}

/// Result of a call. On failure, `gaussian_last_error` starts with the status code in brackets,
/// for example `[E_FILE_INVALID] truncated file`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GaussianStatus {
    /// The call worked.
    Ok = 0,
    /// `E_INVALID_ARGUMENT`: an argument was null, the wrong length, out of range or not finite.
    InvalidArgument = 1,
    /// `E_FILE_INVALID`: a splat or rig file could not be decoded.
    FileInvalid = 2,
    /// `E_RELEASED`: the scene or rig was already released.
    Released = 3,
    /// `E_GPU_LOST`: the GPU could not be opened or stopped working.
    GpuLost = 4,
    /// `E_INTERNAL`: the engine hit a bug. The message has the details.
    Internal = 5,
    /// `E_BINDING_STALE`: a newer bind replaced this one, or the rig's identity changed.
    BindingStale = 6,
    /// `E_REGION_UNAVAILABLE`: the bound rig has no vertices in the region.
    RegionUnavailable = 7,
}

impl GaussianStatus {
    /// The stable code that `gaussian_last_error` starts with. Empty for `Ok`.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Ok => "",
            Self::InvalidArgument => "E_INVALID_ARGUMENT",
            Self::FileInvalid => "E_FILE_INVALID",
            Self::Released => "E_RELEASED",
            Self::GpuLost => "E_GPU_LOST",
            Self::Internal => "E_INTERNAL",
            Self::BindingStale => "E_BINDING_STALE",
            Self::RegionUnavailable => "E_REGION_UNAVAILABLE",
        }
    }
}

/// A failed call: the status to return and the message for `gaussian_last_error`.
#[derive(Debug)]
struct Failure {
    status: GaussianStatus,
    message: String,
}

impl Failure {
    fn new(status: GaussianStatus, message: impl Display) -> Self {
        Self { status, message: message.to_string() }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self { status: GaussianStatus::InvalidArgument, message }
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Self::from(message.to_owned())
    }
}

/// Result of `gaussian_view_render`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GaussianFrame {
    /// A new frame was presented.
    Presented = 0,
    /// Nothing changed since the last frame.
    Unchanged = 1,
    /// No drawable was ready, or the GPU was just recreated. Call again on the next frame.
    Skipped = 2,
    /// The GPU failed twice in a row. Report `gaussian_last_error` (`E_GPU_LOST`) once. The view
    /// then returns `Stopped` until `gaussian_view_set_scene` is called.
    Failed = 3,
    /// Nothing is drawn after a failure. Keep calling; it costs nothing.
    Stopped = 4,
}

/// File formats. Values outside this list are errors.
pub const GAUSSIAN_FORMAT_AUTO: u32 = 0;
/// Binary little-endian PLY.
pub const GAUSSIAN_FORMAT_PLY: u32 = 1;
/// SPZ, versions 2 to 4.
pub const GAUSSIAN_FORMAT_SPZ: u32 = 2;
/// Headerless `.splat`.
pub const GAUSSIAN_FORMAT_SPLAT: u32 = 3;

/// PLY and `.splat` axes: Y down, Z forward.
pub const GAUSSIAN_AXES_Y_DOWN: u32 = 0;
/// PLY and `.splat` axes: Y up, Z back.
pub const GAUSSIAN_AXES_Y_UP: u32 = 1;

/// Head, neck, shoulders and upper chest.
pub const GAUSSIAN_REGION_BUST: u32 = 0;
/// Left hand.
pub const GAUSSIAN_REGION_LEFT_HAND: u32 = 1;
/// Right hand.
pub const GAUSSIAN_REGION_RIGHT_HAND: u32 = 2;

/// A scene attached to a rig by `gaussian_scene_bind`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GaussianBinding {
    /// Pass to `gaussian_scene_binding_is_stale` and `gaussian_scene_set_region_opacity`.
    pub ticket: u64,
    /// Largest distance from a splat to the surface, in metres. A large value means a wrong alignment.
    pub max_distance: f32,
    /// Bit `1 << GAUSSIAN_REGION_*` is set for each region the rig has.
    pub regions: u32,
}

/// Facts about a decoded scene.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GaussianSceneInfo {
    /// Splats in the scene.
    pub splat_count: u32,
    /// Splats left out as invalid.
    pub skipped_count: u32,
    /// Highest spherical-harmonic degree.
    pub sh_degree: u32,
    /// Smallest corner of the splat centers.
    pub min: [f32; 3],
    /// Largest corner of the splat centers.
    pub max: [f32; 3],
}

/// Array lengths that a rig expects.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct GaussianRigInfo {
    /// Identity coefficients. Zero if the identity is baked in.
    pub identity_count: u32,
    /// Expression coefficients.
    pub expression_count: u32,
    /// Joints. Rotations have three values for each.
    pub joint_count: u32,
}

/// Places a cloud on a rig: scale, then rotation, then translation.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianAlignment {
    /// Uniform scale.
    pub scale: f32,
    /// Quaternion (x, y, z, w).
    pub rotation: [f32; 4],
    /// Translation in metres.
    pub translation: [f32; 3],
}

/// One frame of rig parameters. A null pointer leaves that field at its last value.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianRigFrame {
    /// One float per expression component, or null.
    pub expression: *const f32,
    /// Number of floats at `expression`.
    pub expression_length: usize,
    /// A bone-aligned axis-angle triplet per joint in radians, or null.
    pub rotations: *const f32,
    /// Number of floats at `rotations`.
    pub rotations_length: usize,
    /// Root joint offset in metres as three floats, or null.
    pub translation: *const f32,
}

/// A perspective camera.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianCamera {
    /// Position.
    pub eye: [f32; 3],
    /// Point to look at.
    pub target: [f32; 3],
    /// Up direction.
    pub up: [f32; 3],
    /// Vertical field of view in radians.
    pub vertical_fov: f32,
    /// Near plane distance.
    pub near: f32,
    /// Far plane distance.
    pub far: f32,
}

/// A scene shown in a native view.
pub struct GaussianView(View);

fn set_error(message: &str) {
    let message = CString::new(message.replace('\0', " ")).unwrap_or_default();
    LAST_ERROR.with_borrow_mut(|slot| *slot = message);
}

/// Runs `body`, turning failures and panics into a status and a coded message.
fn guard<T>(body: impl FnOnce() -> Result<T, Failure>) -> Result<T, GaussianStatus> {
    let failure = match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(value)) => return Ok(value),
        Ok(Err(failure)) => failure,
        Err(panic) => {
            let message = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("unknown");
            Failure::new(GaussianStatus::Internal, message)
        }
    };
    set_error(&format!("[{}] {}", failure.status.code(), failure.message));
    Err(failure.status)
}

/// Runs a release that reports nothing to its caller. A panic still sets `gaussian_last_error`.
fn release(body: impl FnOnce()) {
    let _ = guard(|| {
        body();
        Ok(())
    });
}

fn status(body: impl FnOnce() -> Result<(), Failure>) -> GaussianStatus {
    guard(body).err().unwrap_or(GaussianStatus::Ok)
}

/// A scene too large for the GPU is the caller's to fix. Every other render error is a lost GPU.
fn render_failure(error: RenderError) -> Failure {
    let status = match error {
        RenderError::TooManySplats { .. } => GaussianStatus::InvalidArgument,
        _ => GaussianStatus::GpuLost,
    };
    Failure::new(status, error)
}

fn invalid(error: impl Display) -> Failure {
    Failure::new(GaussianStatus::InvalidArgument, error)
}

fn scene(id: u32) -> Result<Arc<Scene>, Failure> {
    SCENES.get(id).ok_or_else(|| Failure::new(GaussianStatus::Released, "scene was already released"))
}

fn rig(id: u32) -> Result<Arc<Rig>, Failure> {
    RIGS.get(id).ok_or_else(|| Failure::new(GaussianStatus::Released, "rig was already released"))
}

/// # Safety
/// A non-null `data` must be readable for `length` values.
unsafe fn values<'a, T>(data: *const T, length: usize) -> Result<&'a [T], String> {
    if data.is_null() {
        return if length == 0 { Ok(&[]) } else { Err("data is null".into()) };
    }
    if !data.is_aligned() {
        return Err("data is not aligned".into());
    }
    // SAFETY: the caller guarantees the length, and the pointer is non-null and aligned.
    Ok(unsafe { slice::from_raw_parts(data, length) })
}

/// Returns `GAUSSIAN_ABI_VERSION` of the linked library.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_abi_version() -> u32 {
    GAUSSIAN_ABI_VERSION
}

/// Describes the last failure on this thread. Valid until the next call on this thread.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_last_error() -> *const c_char {
    LAST_ERROR.with_borrow(|message| message.as_ptr())
}

/// Decodes a splat file into a new scene. Release it with `gaussian_scene_release`.
///
/// # Safety
/// `data` must be readable for `length` bytes. `out_scene` and `out_info` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_scene_load(
    data: *const u8,
    length: usize,
    format: u32,
    axes: u32,
    out_scene: *mut u32,
    out_info: *mut GaussianSceneInfo,
) -> GaussianStatus {
    status(|| {
        let format = match format {
            GAUSSIAN_FORMAT_AUTO => None,
            GAUSSIAN_FORMAT_PLY => Some(Format::Ply),
            GAUSSIAN_FORMAT_SPZ => Some(Format::Spz),
            GAUSSIAN_FORMAT_SPLAT => Some(Format::Splat),
            other => return Err(invalid(format_args!("unknown format {other}"))),
        };
        let axes = match axes {
            GAUSSIAN_AXES_Y_DOWN => SourceAxes::YDown,
            GAUSSIAN_AXES_Y_UP => SourceAxes::YUp,
            other => return Err(invalid(format_args!("unknown axes {other}"))),
        };
        // SAFETY: guaranteed by the caller.
        let bytes = unsafe { values(data, length) }?;
        let scene = Scene::decode(bytes, format, axes)
            .map_err(|error| Failure::new(GaussianStatus::FileInvalid, error))?;
        let bounds = scene.bounds();
        let info = GaussianSceneInfo {
            splat_count: scene.cloud().len() as u32,
            skipped_count: scene.skipped() as u32,
            sh_degree: u32::from(scene.cloud().sh_degree()),
            min: bounds.min.to_array(),
            max: bounds.max.to_array(),
        };
        // SAFETY: guaranteed by the caller.
        unsafe {
            out_info.write(info);
            out_scene.write(SCENES.insert(scene));
        }
        Ok(())
    })
}

/// Releases a scene. Views that show it keep it alive. Unknown numbers are ignored.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_scene_release(scene: u32) {
    release(|| {
        SCENES.remove(scene);
    });
}

/// Attaches a scene to a rig in its rest pose. `alignment` may be null.
///
/// When binds of one scene overlap, the last one called is attached, whichever finishes first.
/// The others still succeed, with a ticket that is already stale.
///
/// # Safety
/// `alignment` must be null or readable. `out_binding` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_scene_bind(
    scene: u32,
    rig: u32,
    alignment: *const GaussianAlignment,
    out_binding: *mut GaussianBinding,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let alignment = unsafe { alignment.as_ref() }.map_or_else(Alignment::default, |a| Alignment {
            scale: a.scale,
            rotation: Quat::from_array(a.rotation),
            translation: Vec3::from(a.translation),
        });
        let bound = self::scene(scene)?.bind(self::rig(rig)?, alignment).map_err(invalid)?;
        let regions = (0..).zip(bound.regions).filter(|&(_, has)| has).fold(0, |bits, (i, _)| bits | 1 << i);
        let binding = GaussianBinding { ticket: bound.ticket, max_distance: bound.max_distance, regions };
        // SAFETY: guaranteed by the caller.
        unsafe { out_binding.write(binding) };
        Ok(())
    })
}

/// Writes whether `ticket` is stale: a newer bind replaced it, or the rig's identity changed.
///
/// # Safety
/// `out_stale` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_scene_binding_is_stale(
    scene: u32,
    ticket: u64,
    out_stale: *mut bool,
) -> GaussianStatus {
    status(|| {
        let stale = self::scene(scene)?.is_stale(ticket);
        // SAFETY: guaranteed by the caller.
        unsafe { out_stale.write(stale) };
        Ok(())
    })
}

/// Fades one region of the scene bound with `ticket`. `opacity` is clamped to `[0, 1]`.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_scene_set_region_opacity(
    scene: u32,
    ticket: u64,
    region: u32,
    opacity: f32,
) -> GaussianStatus {
    status(|| {
        let region = Region::ALL.get(region as usize).ok_or_else(|| format!("unknown region {region}"))?;
        self::scene(scene)?.set_region_opacity(ticket, *region, opacity).map_err(|error| {
            let status = match error {
                RegionError::Stale => GaussianStatus::BindingStale,
                RegionError::Unavailable => GaussianStatus::RegionUnavailable,
            };
            Failure::new(status, error)
        })
    })
}

/// Reads a `.gnmpack` file into a new rig. Release it with `gaussian_rig_release`.
///
/// # Safety
/// `data` must be readable for `length` bytes. `out_rig` and `out_info` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_rig_load(
    data: *const u8,
    length: usize,
    out_rig: *mut u32,
    out_info: *mut GaussianRigInfo,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let bytes = unsafe { values(data, length) }?;
        let rig = Rig::from_pack(bytes).map_err(|error| Failure::new(GaussianStatus::FileInvalid, error))?;
        let info = GaussianRigInfo {
            identity_count: rig.model().identity_len() as u32,
            expression_count: rig.model().expression_len() as u32,
            joint_count: rig.model().joint_names().len() as u32,
        };
        // SAFETY: guaranteed by the caller.
        unsafe {
            out_info.write(info);
            out_rig.write(RIGS.insert(rig));
        }
        Ok(())
    })
}

/// Releases a rig. Scenes bound to it keep it alive. Unknown numbers are ignored.
#[unsafe(no_mangle)]
pub extern "C" fn gaussian_rig_release(rig: u32) {
    release(|| {
        RIGS.remove(rig);
    });
}

/// Copies the name of joint `index`, cut to fit and null-terminated.
///
/// # Safety
/// `buffer` must be writable for `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_rig_joint_name(
    rig: u32,
    index: u32,
    buffer: *mut c_char,
    capacity: usize,
) -> GaussianStatus {
    status(|| {
        let rig = self::rig(rig)?;
        let name = rig
            .model()
            .joint_names()
            .get(index as usize)
            .ok_or_else(|| format!("rig has no joint {index}"))?;
        if buffer.is_null() || capacity == 0 {
            return Err("buffer is empty".into());
        }
        let length = name.len().min(capacity - 1);
        // SAFETY: `length` is less than `capacity`, which the caller guarantees is writable.
        unsafe {
            buffer.copy_from_nonoverlapping(name.as_ptr().cast(), length);
            buffer.add(length).write(0);
        }
        Ok(())
    })
}

/// # Safety
/// `data` must be readable for `length` floats.
unsafe fn set_parameters(
    rig: u32,
    data: *const f32,
    length: usize,
    set: impl FnOnce(&Rig, &[f32]) -> Result<(), ParameterError>,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        set(&*self::rig(rig)?, unsafe { values(data, length) }?).map_err(invalid)
    })
}

/// Sets the body and face shape.
///
/// # Safety
/// `data` must be readable for `length` floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_rig_set_identity(
    rig: u32,
    data: *const f32,
    length: usize,
) -> GaussianStatus {
    // SAFETY: guaranteed by the caller.
    unsafe { set_parameters(rig, data, length, Rig::set_identity) }
}

/// Sets the expression, rotations and translation that are not null, all under one lock.
///
/// # Safety
/// `frame` must point to a readable `GaussianRigFrame` whose non-null pointers are readable for
/// their lengths, and for three floats in the case of `translation`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_rig_commit_frame(
    rig: u32,
    frame: *const GaussianRigFrame,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let frame = unsafe { frame.as_ref() }.ok_or("frame is null")?;
        // SAFETY: guaranteed by the caller.
        let optional = |data: *const f32, length: usize| unsafe {
            if data.is_null() { Ok(None) } else { values(data, length).map(Some) }
        };
        let translation =
            optional(frame.translation, 3)?.map(|value| Vec3::new(value[0], value[1], value[2]));
        let frame = Frame {
            expression: optional(frame.expression, frame.expression_length)?,
            rotations: optional(frame.rotations, frame.rotations_length)?,
            translation,
        };
        self::rig(rig)?.commit_frame(frame).map_err(invalid)
    })
}

#[cfg(any(target_vendor = "apple", target_os = "android"))]
mod create {
    use std::{ffi::c_void, ptr::NonNull};

    use gaussian_render::{RenderError, SurfaceRenderer};

    use super::{GaussianView, guard, render_failure};
    use crate::View;

    /// # Safety
    /// `open` must be safe to call with `target` until the view is destroyed.
    unsafe fn create_view(
        target: *mut c_void,
        open: unsafe fn(NonNull<c_void>) -> Result<SurfaceRenderer, RenderError>,
    ) -> *mut GaussianView {
        guard(|| {
            let target = NonNull::new(target).ok_or("target is null")?;
            // SAFETY: guaranteed by the caller of `create_view`.
            let view = View::new(Box::new(move || unsafe { open(target) })).map_err(render_failure)?;
            Ok(Box::into_raw(Box::new(GaussianView(view))))
        })
        .unwrap_or(std::ptr::null_mut())
    }

    /// Creates a view that draws into a `CAMetalLayer`. Returns null on failure.
    ///
    /// # Safety
    /// `layer` must be null or point to a `CAMetalLayer`.
    #[cfg(target_vendor = "apple")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn gaussian_view_create_metal(layer: *mut c_void) -> *mut GaussianView {
        // SAFETY: guaranteed by the caller.
        unsafe { create_view(layer, SurfaceRenderer::from_metal_layer) }
    }

    /// Creates a view that draws into an `ANativeWindow`. Returns null on failure.
    ///
    /// # Safety
    /// `window` must be null or an `ANativeWindow` that stays valid until the view is destroyed.
    #[cfg(target_os = "android")]
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn gaussian_view_create_android(window: *mut c_void) -> *mut GaussianView {
        // SAFETY: guaranteed by the caller.
        unsafe { create_view(window, SurfaceRenderer::from_android_window) }
    }
}

/// Destroys a view. Null is ignored.
///
/// # Safety
/// `view` must be null or a live view, and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_view_destroy(view: *mut GaussianView) {
    if !view.is_null() {
        // SAFETY: `create_view` made this pointer, and the caller gives it up.
        release(|| drop(unsafe { Box::from_raw(view) }));
    }
}

/// # Safety
/// `view` must be null or a live view that no other thread is using.
unsafe fn with_view(
    view: *mut GaussianView,
    body: impl FnOnce(&mut View) -> Result<(), Failure>,
) -> GaussianStatus {
    // SAFETY: guaranteed by the caller.
    status(|| body(&mut unsafe { view.as_mut() }.ok_or("view is null")?.0))
}

/// Sets the drawable size in pixels.
///
/// # Safety
/// `view` must be a live view that no other thread is using.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_view_resize(
    view: *mut GaussianView,
    width: u32,
    height: u32,
) -> GaussianStatus {
    let resize = |view: &mut View| {
        view.resize(width, height);
        Ok(())
    };
    // SAFETY: guaranteed by the caller.
    unsafe { with_view(view, resize) }
}

/// Shows a scene. Zero clears the view.
///
/// # Safety
/// `view` must be a live view that no other thread is using.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_view_set_scene(view: *mut GaussianView, scene: u32) -> GaussianStatus {
    let set = |view: &mut View| {
        view.set_scene(if scene == 0 { None } else { Some(self::scene(scene)?) }).map_err(render_failure)
    };
    // SAFETY: guaranteed by the caller.
    unsafe { with_view(view, set) }
}

/// Sets the camera. Null frames the whole scene from the front.
///
/// # Safety
/// `view` must be a live view that no other thread is using. `camera` must be null or readable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_view_set_camera(
    view: *mut GaussianView,
    camera: *const GaussianCamera,
) -> GaussianStatus {
    // SAFETY: guaranteed by the caller.
    let lens = unsafe { camera.as_ref() }.map(|camera| Lens {
        eye: Vec3::from(camera.eye),
        target: Vec3::from(camera.target),
        up: Vec3::from(camera.up),
        vertical_fov: camera.vertical_fov,
        near: camera.near,
        far: camera.far,
    });
    let set = |view: &mut View| {
        if lens.is_some_and(|lens| lens.camera([1, 1]).is_none()) {
            return Err("camera does not describe a valid view".into());
        }
        view.set_lens(lens);
        Ok(())
    };
    // SAFETY: guaranteed by the caller.
    unsafe { with_view(view, set) }
}

/// Sets the colour behind the splats, with straight alpha in `[0, 1]`.
///
/// # Safety
/// `view` must be a live view that no other thread is using.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_view_set_background(
    view: *mut GaussianView,
    red: f32,
    green: f32,
    blue: f32,
    alpha: f32,
) -> GaussianStatus {
    let set = |view: &mut View| {
        view.set_background(Vec4::new(red, green, blue, alpha));
        Ok(())
    };
    // SAFETY: guaranteed by the caller.
    unsafe { with_view(view, set) }
}

/// Draws a frame if anything changed. Call once per display refresh.
///
/// # Safety
/// `view` must be a live view that no other thread is using.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_view_render(view: *mut GaussianView) -> GaussianFrame {
    guard(|| {
        // SAFETY: guaranteed by the caller.
        let view = unsafe { view.as_mut() }.ok_or("view is null")?;
        let outcome = view.0.render().map_err(render_failure)?;
        Ok(match outcome {
            RenderOutcome::Presented => GaussianFrame::Presented,
            RenderOutcome::Unchanged => GaussianFrame::Unchanged,
            RenderOutcome::Skipped => GaussianFrame::Skipped,
            RenderOutcome::Stopped => GaussianFrame::Stopped,
        })
    })
    .unwrap_or(GaussianFrame::Failed)
}
