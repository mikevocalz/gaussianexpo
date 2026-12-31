//! The C ABI. `include/gaussian_engine.h` is generated from this file.
//!
//! Scenes and rigs are numbers and may be used from any thread. A view is a pointer and
//! belongs to one thread at a time. Functions return a [`GaussianStatus`]; after a failure,
//! [`gaussian_last_error`] describes it.

use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char},
    fmt::Display,
    panic::{AssertUnwindSafe, catch_unwind},
    slice,
    sync::Arc,
};

use crate::{
    AvatarError, Bound, CommitError, Frame, Plan, Profile, RegionError, RenderOutcome, Rig, Scene, Target,
    View,
    driver::{
        self, Conversation, DriverError, Eye, Face, Hand, HandBinding, IdleSetup, Input, Options, Side,
        SpeechTrack, Target as ExpressionTarget,
    },
    export::{SplatExport, WorldPlacement, WorldSplat},
    registry::Registry,
    view::Lens,
};
use gaussian_core::{
    SourceAxes,
    glam::{Quat, Vec3, Vec4},
};
use gaussian_gnm::{Alignment, ParameterError, Region};
use gaussian_io::Format;
use gaussian_render::RenderError;

/// Changes when the ABI does. Callers compare it with their header.
pub const GAUSSIAN_ABI_VERSION: u32 = 10;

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
    /// `E_RELEASED`: the scene, rig or driver was already released.
    Released = 3,
    /// `E_GPU_LOST`: the GPU could not be opened or stopped working.
    GpuLost = 4,
    /// `E_INTERNAL`: the engine hit a bug. The message has the details.
    Internal = 5,
    /// `E_BINDING_STALE`: a newer bind replaced this one, or the rig's identity changed.
    BindingStale = 6,
    /// `E_REGION_UNAVAILABLE`: the bound rig has no vertices in the region.
    RegionUnavailable = 7,
    /// `E_MANIFEST_INVALID`: the bundle's manifest is not valid v1.
    ManifestInvalid = 8,
    /// `E_ASSET_READ`: an asset could not be read, or arrived with the wrong length.
    AssetRead = 9,
    /// `E_HASH_MISMATCH`: an asset's SHA-256 differs from the manifest.
    HashMismatch = 10,
    /// `E_CLOUD_TOO_LARGE`: the cloud has more splats than the target allows.
    CloudTooLarge = 11,
    /// `E_PROFILE_UNSUPPORTED`: the rig is neither Head v4 nor Body v4.
    ProfileUnsupported = 12,
    /// `E_RIG_OWNED`: a driver owns the rig.
    RigOwned = 13,
    /// `E_TIME_REWOUND`: a driver's time went backwards without a reset.
    TimeRewound = 14,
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
            Self::ManifestInvalid => "E_MANIFEST_INVALID",
            Self::AssetRead => "E_ASSET_READ",
            Self::HashMismatch => "E_HASH_MISMATCH",
            Self::CloudTooLarge => "E_CLOUD_TOO_LARGE",
            Self::ProfileUnsupported => "E_PROFILE_UNSUPPORTED",
            Self::RigOwned => "E_RIG_OWNED",
            Self::TimeRewound => "E_TIME_REWOUND",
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

impl From<AvatarError> for Failure {
    fn from(error: AvatarError) -> Self {
        let status = match error {
            AvatarError::Manifest(_) => GaussianStatus::ManifestInvalid,
            AvatarError::MaxSplatCount(_) => GaussianStatus::InvalidArgument,
            AvatarError::CloudTooLarge { .. } => GaussianStatus::CloudTooLarge,
            AvatarError::AssetLength { .. } => GaussianStatus::AssetRead,
            AvatarError::HashMismatch(_) => GaussianStatus::HashMismatch,
            AvatarError::File { .. } => GaussianStatus::FileInvalid,
            AvatarError::ProfileUnsupported { .. } => GaussianStatus::ProfileUnsupported,
        };
        Self::new(status, error)
    }
}

impl From<DriverError> for Failure {
    fn from(error: DriverError) -> Self {
        let status = match error {
            DriverError::Invalid(_) => GaussianStatus::InvalidArgument,
            DriverError::TimeRewound { .. } => GaussianStatus::TimeRewound,
            DriverError::Owned => GaussianStatus::RigOwned,
            DriverError::Released => GaussianStatus::Released,
        };
        Self::new(status, error)
    }
}

impl From<CommitError> for Failure {
    fn from(error: CommitError) -> Self {
        match error {
            CommitError::Parameter(error) => invalid(error),
            CommitError::Owned => Self::new(GaussianStatus::RigOwned, error),
        }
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

/// Bundle targets, as the keys of the manifest's `targets`. Values outside this list are errors.
pub const GAUSSIAN_TARGET_VISION_OS_27: u32 = 0;
/// `androidXR`.
pub const GAUSSIAN_TARGET_ANDROID_XR: u32 = 1;
/// `standalone`: a phone or tablet.
pub const GAUSSIAN_TARGET_STANDALONE: u32 = 2;

/// The cloud of a bundle. Values outside this list are errors.
pub const GAUSSIAN_ASSET_SPLATS: u32 = 0;
/// The rig of a bundle.
pub const GAUSSIAN_ASSET_RIG: u32 = 1;

/// The GNM rig an avatar drives.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GaussianProfile {
    /// 68 expressions and 4 joints.
    HeadV4 = 0,
    /// 383 expressions and 64 joints.
    BodyV4 = 1,
}

/// One asset of a bundle to read from the app.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianAsset {
    /// The name in the bundle, such as `splats.ply`. Valid while the plan is.
    pub path: *const c_char,
    /// The exact length to read.
    pub bytes: u32,
}

/// A loaded avatar: a scene and a rig, each released on its own, and their binding.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianAvatar {
    /// Release with `gaussian_scene_release`.
    pub scene: u32,
    /// Facts about the scene.
    pub scene_info: GaussianSceneInfo,
    /// Release with `gaussian_rig_release`.
    pub rig: u32,
    /// Facts about the rig.
    pub rig_info: GaussianRigInfo,
    /// The scene's binding to the rig.
    pub binding: GaussianBinding,
    /// The rig's profile.
    pub profile: GaussianProfile,
}

/// Left, for `GaussianHandBinding::side`. Values outside this list are errors.
pub const GAUSSIAN_SIDE_LEFT: u32 = 0;
/// Right.
pub const GAUSSIAN_SIDE_RIGHT: u32 = 1;

/// Maps one tracked `OpenXR` joint onto one rig joint.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianHandBinding {
    /// The rig joint's name, null-terminated.
    pub joint: *const c_char,
    /// `GAUSSIAN_SIDE_LEFT` or `GAUSSIAN_SIDE_RIGHT`.
    pub side: u32,
    /// The tracked joint that drives `joint`, as an `XrHandJointEXT` index.
    pub source: u32,
    /// The tracked joint the rotation is relative to.
    pub parent: u32,
    /// Neutral inverse-parent times child rotation (x, y, z, w).
    pub rest: [f32; 4],
    /// GNM bone axes in neutral child space (x, y, z, w).
    pub basis: [f32; 4],
}

/// What a driver is created with. Every pointer may be null when its count is zero.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianDriverOptions {
    /// Speech frames of one coefficient per expression channel, back to back, or null.
    pub speech: *const f32,
    /// Floats at `speech`.
    pub speech_length: usize,
    /// Speech frames per second.
    pub speech_frames_per_second: f64,
    /// Hand calibration.
    pub hand_bindings: *const GaussianHandBinding,
    /// Entries at `hand_bindings`.
    pub hand_binding_count: usize,
    /// Expression targets, each one coefficient per expression channel, back to back.
    pub targets: *const f32,
    /// Targets at `targets`.
    pub target_count: usize,
    /// One null-terminated name per target, or null when `target_count` is zero.
    pub target_names: *const *const c_char,
    /// Non-zero turns idle motion on.
    pub idle: u8,
    /// Seeds idle motion.
    pub idle_seed: u64,
    /// Non-zero when the rig's channels are the 68 `OpenXR` channels in order (`head-v4`).
    pub openxr_face: u8,
}

/// No conversation state, for `GaussianDriverInput::conversation`: speaking while the speech
/// track is voiced. Values outside this list are errors.
pub const GAUSSIAN_CONVERSATION_AUTO: u32 = 0;
/// Listening.
pub const GAUSSIAN_CONVERSATION_LISTENING: u32 = 1;
/// Speaking.
pub const GAUSSIAN_CONVERSATION_SPEAKING: u32 = 2;
/// Thinking.
pub const GAUSSIAN_CONVERSATION_THINKING: u32 = 3;

/// One eye's direction in avatar-local radians.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianEye {
    /// Positive turns +Z toward +X.
    pub yaw: f32,
    /// Positive looks up.
    pub pitch: f32,
}

/// One tracked hand.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianHand {
    /// 26 quaternions (x, y, z, w) in `XrHandJointEXT` order.
    pub orientations: *const f32,
    /// Floats at `orientations`.
    pub orientations_length: usize,
    /// One byte per joint, non-zero when valid.
    pub valid: *const u8,
    /// Bytes at `valid`.
    pub valid_length: usize,
}

/// One driver input. A null pointer means that input is not tracked now.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaussianDriverInput {
    /// Seconds on the speech clock, from 0 to one week (604800).
    pub time_seconds: f64,
    /// Tracked face weights, one per expression channel, or null.
    pub face_weights: *const f32,
    /// Floats at `face_weights`.
    pub face_weights_length: usize,
    /// One byte per channel, non-zero when tracked, or null for all tracked.
    pub face_tracked: *const u8,
    /// Bytes at `face_tracked`.
    pub face_tracked_length: usize,
    /// Left eye gaze, or null.
    pub left_eye: *const GaussianEye,
    /// Right eye gaze, or null.
    pub right_eye: *const GaussianEye,
    /// Left hand, or null.
    pub left_hand: *const GaussianHand,
    /// Right hand, or null.
    pub right_hand: *const GaussianHand,
    /// An axis-angle triplet per joint, or null.
    pub pose_rotations: *const f32,
    /// Floats at `pose_rotations`.
    pub pose_rotations_length: usize,
    /// Root position as three floats, or null.
    pub pose_translation: *const f32,
    /// One weight per expression target, or null.
    pub pose_weights: *const f32,
    /// Floats at `pose_weights`.
    pub pose_weights_length: usize,
    /// One of the `GAUSSIAN_CONVERSATION_` values.
    pub conversation: u32,
    /// Where idle gaze rests, or null for straight ahead.
    pub look: *const GaussianEye,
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

/// A bundle whose manifest passed for one target, waiting for its assets.
pub struct GaussianAvatarPlan(Plan);

/// One scene's posed splats, written into a caller's buffer for another renderer.
pub struct GaussianSplatExport(SplatExport);

/// A rig's one writer.
pub struct GaussianDriver {
    rig: Arc<Rig>,
    token: u64,
}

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

fn scene_info(scene: &Scene) -> GaussianSceneInfo {
    let bounds = scene.bounds();
    GaussianSceneInfo {
        splat_count: scene.cloud().len() as u32,
        skipped_count: scene.skipped() as u32,
        sh_degree: u32::from(scene.cloud().sh_degree()),
        min: bounds.min.to_array(),
        max: bounds.max.to_array(),
    }
}

fn rig_info(rig: &Rig) -> GaussianRigInfo {
    GaussianRigInfo {
        identity_count: rig.model().identity_len() as u32,
        expression_count: rig.model().expression_len() as u32,
        joint_count: rig.model().joint_names().len() as u32,
    }
}

fn binding(bound: &Bound) -> GaussianBinding {
    let regions = (0..).zip(bound.regions).filter(|&(_, has)| has).fold(0, |bits, (i, _)| bits | 1 << i);
    GaussianBinding { ticket: bound.ticket, max_distance: bound.max_distance, regions }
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
        let info = scene_info(&scene);
        // SAFETY: guaranteed by the caller.
        unsafe {
            out_info.write(info);
            out_scene.write(SCENES.insert(scene));
        }
        Ok(())
    })
}

/// Starts exporting a scene's posed splats for a renderer outside this library, such as an XR
/// engine's own splat pass. The export keeps the scene alive and solves its driver, like a view.
/// Destroy it with `gaussian_export_destroy`.
///
/// # Safety
/// `out_export` and `out_splat_count` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_export_create(
    scene: u32,
    out_export: *mut *mut GaussianSplatExport,
    out_splat_count: *mut u32,
) -> GaussianStatus {
    status(|| {
        let export = SplatExport::new(self::scene(scene)?);
        let count = u32::try_from(export.splat_count()).map_err(invalid)?;
        // SAFETY: guaranteed by the caller.
        unsafe {
            out_splat_count.write(count);
            out_export.write(Box::into_raw(Box::new(GaussianSplatExport(export))));
        }
        Ok(())
    })
}

/// Writes every splat placed in the world into `out`, unless the scene, its pose and `placement`
/// are unchanged since the last write. `out_written` says whether it wrote. A null `placement`
/// means the scene's own space. On failure nothing is written.
///
/// # Safety
/// `handle` must be a live export that no other thread is using. `placement` must be null or
/// readable. `out` must be writable for `capacity` splats. `out_written` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_export_write(
    handle: *mut GaussianSplatExport,
    placement: *const WorldPlacement,
    out: *mut WorldSplat,
    capacity: usize,
    out_written: *mut bool,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let export = &mut unsafe { handle.as_mut() }.ok_or("export is null")?.0;
        // SAFETY: guaranteed by the caller.
        let placement = unsafe { placement.as_ref() }.copied().unwrap_or_default();
        if out.is_null() || !out.is_aligned() {
            return Err(invalid("out is null or misaligned"));
        }
        // Only the splats the scene has are touched, whatever the capacity.
        let length = capacity.min(export.splat_count());
        // SAFETY: guaranteed by the caller, and `length` is at most `capacity`.
        let out = unsafe { std::slice::from_raw_parts_mut(out, length) };
        let written = export.write(&placement, out).map_err(invalid)?;
        // SAFETY: guaranteed by the caller.
        unsafe { out_written.write(written) };
        Ok(())
    })
}

/// Copies the bound rig's expression coefficients, after its driver solved, for a renderer that
/// deforms the splats itself. On `head-v4` they are the 68 `OpenXR` face channels in order.
/// `out_count` receives how many were copied. Fails with `E_INVALID_ARGUMENT` when the scene is
/// unbound or `capacity` is too small, writing nothing.
///
/// # Safety
/// `handle` must be a live export. `out` must be writable for `capacity` floats. `out_count` must
/// be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_export_expression(
    handle: *const GaussianSplatExport,
    out: *mut f32,
    capacity: usize,
    out_count: *mut u32,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let export = &unsafe { handle.as_ref() }.ok_or("export is null")?.0;
        if out.is_null() || !out.is_aligned() {
            return Err(invalid("out is null or misaligned"));
        }
        // SAFETY: guaranteed by the caller.
        let out = unsafe { std::slice::from_raw_parts_mut(out, capacity) };
        let count = export.expression(out).map_err(invalid)?;
        // SAFETY: guaranteed by the caller.
        unsafe { out_count.write(u32::try_from(count).map_err(invalid)?) };
        Ok(())
    })
}

/// Makes the next `gaussian_export_write` fill the buffer even if nothing changed.
///
/// # Safety
/// `handle` must be null or a live export that no other thread is using.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_export_invalidate(handle: *mut GaussianSplatExport) {
    // SAFETY: guaranteed by the caller.
    if let Some(export) = unsafe { handle.as_mut() } {
        export.0.invalidate();
    }
}

/// Destroys an export, releasing its hold on the scene.
///
/// # Safety
/// `handle` must be null or a live export that no other thread is using. It is invalid afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_export_destroy(handle: *mut GaussianSplatExport) {
    if !handle.is_null() {
        // SAFETY: `gaussian_export_create` made this pointer, and the caller gives it up.
        release(|| drop(unsafe { Box::from_raw(handle) }));
    }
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
        // SAFETY: guaranteed by the caller.
        unsafe { out_binding.write(binding(&bound)) };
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

/// Checks a bundle's `manifest.json` and splat count for `target`, before any asset is read.
/// Release the plan with `gaussian_avatar_plan_release`.
///
/// `max_splat_count` may be null. Otherwise it lowers the target's cap; a higher value has no effect.
///
/// # Safety
/// `manifest` must be readable for `length` bytes. `max_splat_count` must be null or readable.
/// `out_plan` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_avatar_plan(
    manifest: *const u8,
    length: usize,
    target: u32,
    max_splat_count: *const f64,
    out_plan: *mut *mut GaussianAvatarPlan,
) -> GaussianStatus {
    status(|| {
        let target = match target {
            GAUSSIAN_TARGET_VISION_OS_27 => Target::VisionOs27,
            GAUSSIAN_TARGET_ANDROID_XR => Target::AndroidXr,
            GAUSSIAN_TARGET_STANDALONE => Target::Standalone,
            other => return Err(invalid(format_args!("unknown target {other}"))),
        };
        // SAFETY: guaranteed by the caller.
        let (manifest, cap) = unsafe { (values(manifest, length)?, max_splat_count.as_ref().copied()) };
        let plan = Plan::new(manifest, target, cap)?;
        // SAFETY: guaranteed by the caller.
        unsafe { out_plan.write(Box::into_raw(Box::new(GaussianAvatarPlan(plan)))) };
        Ok(())
    })
}

/// Writes the name and length of one asset to read: `GAUSSIAN_ASSET_SPLATS` or `GAUSSIAN_ASSET_RIG`.
///
/// # Safety
/// `plan` must come from `gaussian_avatar_plan` and not be released. `out_asset` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_avatar_plan_asset(
    plan: *const GaussianAvatarPlan,
    asset: u32,
    out_asset: *mut GaussianAsset,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let plan = unsafe { plan.as_ref() }.ok_or("plan is null")?;
        let asset = match asset {
            GAUSSIAN_ASSET_SPLATS => plan.0.splats(),
            GAUSSIAN_ASSET_RIG => plan.0.rig(),
            other => return Err(invalid(format_args!("unknown asset {other}"))),
        };
        let path: &CStr = asset.path;
        // SAFETY: guaranteed by the caller.
        unsafe { out_asset.write(GaussianAsset { path: path.as_ptr(), bytes: asset.bytes }) };
        Ok(())
    })
}

/// Verifies both assets against the manifest, decodes them and binds the scene to the rig.
/// The plan stays valid and may be released at once.
///
/// # Safety
/// `plan` must come from `gaussian_avatar_plan` and not be released. `splats` and `rig` must be
/// readable for their lengths. `out_avatar` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_avatar_plan_load(
    plan: *const GaussianAvatarPlan,
    splats: *const u8,
    splats_length: usize,
    rig: *const u8,
    rig_length: usize,
    out_avatar: *mut GaussianAvatar,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let (plan, splats, rig) = unsafe {
            let plan = &plan.as_ref().ok_or("plan is null")?.0;
            (plan, values(splats, splats_length)?, values(rig, rig_length)?)
        };
        let decoded = plan.decode(splats, rig)?;
        let (scene_info, rig_info) = (scene_info(&decoded.scene), rig_info(&decoded.rig));
        let (scene, rig) = (SCENES.insert(decoded.scene), RIGS.insert(decoded.rig));
        let bound = self::scene(scene)?.bind(self::rig(rig)?, plan.alignment()).map_err(|error| {
            SCENES.remove(scene);
            RIGS.remove(rig);
            Failure::new(
                GaussianStatus::FileInvalid,
                format_args!("rig.gnmpack does not fit the cloud: {error}"),
            )
        })?;
        let profile = match decoded.profile {
            Profile::HeadV4 => GaussianProfile::HeadV4,
            Profile::BodyV4 => GaussianProfile::BodyV4,
        };
        let avatar = GaussianAvatar { scene, scene_info, rig, rig_info, binding: binding(&bound), profile };
        // SAFETY: guaranteed by the caller.
        unsafe { out_avatar.write(avatar) };
        Ok(())
    })
}

/// Releases a plan. Null is ignored.
///
/// # Safety
/// `plan` must be null or come from `gaussian_avatar_plan`, and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_avatar_plan_release(plan: *mut GaussianAvatarPlan) {
    if !plan.is_null() {
        // SAFETY: `gaussian_avatar_plan` made this pointer, and the caller gives it up.
        release(|| drop(unsafe { Box::from_raw(plan) }));
    }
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
        let info = rig_info(&rig);
        // SAFETY: guaranteed by the caller.
        unsafe {
            out_info.write(info);
            out_rig.write(RIGS.insert(rig));
        }
        Ok(())
    })
}

/// # Safety
/// `options` must be readable, and so must each of its arrays for its count.
unsafe fn driver_options(rig: &Rig, options: &GaussianDriverOptions) -> Result<Options, Failure> {
    let expressions = rig.model().expression_len();
    // SAFETY: guaranteed by the caller.
    let (speech, bindings, targets) = unsafe {
        (
            values(options.speech, options.speech_length)?,
            values(options.hand_bindings, options.hand_binding_count)?,
            values(
                options.targets,
                options.target_count.checked_mul(expressions).ok_or("too many targets")?,
            )?,
        )
    };
    let speech = (!options.speech.is_null()).then(|| SpeechTrack {
        frames: speech.to_vec(),
        frames_per_second: options.speech_frames_per_second,
    });
    let hands = bindings
        .iter()
        .map(|b| {
            if b.joint.is_null() {
                return Err(Failure::from("handBindings: joint is null"));
            }
            // SAFETY: guaranteed by the caller.
            let joint = unsafe { CStr::from_ptr(b.joint) }.to_string_lossy().into_owned();
            let side = match b.side {
                GAUSSIAN_SIDE_LEFT => Side::Left,
                GAUSSIAN_SIDE_RIGHT => Side::Right,
                other => return Err(invalid(format_args!("handBindings: unknown side {other}"))),
            };
            Ok(HandBinding {
                joint,
                side,
                source: b.source as usize,
                parent: b.parent as usize,
                rest: Quat::from_array(b.rest),
                basis: Quat::from_array(b.basis),
            })
        })
        .collect::<Result<_, _>>()?;
    // SAFETY: guaranteed by the caller.
    let names = unsafe { values(options.target_names, options.target_count)? };
    let targets = names
        .iter()
        .zip(targets.chunks(expressions.max(1)))
        .map(|(&name, delta)| {
            if name.is_null() {
                return Err(Failure::from("expressionTargets: name is null"));
            }
            // SAFETY: guaranteed by the caller.
            let name = unsafe { CStr::from_ptr(name) }.to_string_lossy().into_owned();
            Ok(ExpressionTarget { name, delta: delta.to_vec() })
        })
        .collect::<Result<_, _>>()?;
    let idle = (options.idle != 0)
        .then_some(IdleSetup { seed: options.idle_seed, openxr_face: options.openxr_face != 0 });
    Ok(Options { speech, hands, targets, idle })
}

/// # Safety
/// Every non-null pointer in `input` must be readable for its length.
unsafe fn driver_input(input: &GaussianDriverInput) -> Result<Input, Failure> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let face = if input.face_weights.is_null() {
            None
        } else {
            let tracked = (!input.face_tracked.is_null())
                .then(|| {
                    values(input.face_tracked, input.face_tracked_length)
                        .map(|t| t.iter().map(|&b| b != 0).collect())
                })
                .transpose()?;
            Some(Face { weights: values(input.face_weights, input.face_weights_length)?.to_vec(), tracked })
        };
        let eye = |eye: *const GaussianEye| eye.as_ref().map(|e| Eye { yaw: e.yaw, pitch: e.pitch });
        let hand = |hand: *const GaussianHand| -> Result<Option<Hand>, Failure> {
            let Some(hand) = hand.as_ref() else { return Ok(None) };
            let floats = values(hand.orientations, hand.orientations_length)?;
            if floats.len() % 4 != 0 {
                return Err("hand orientations must be whole quaternions".into());
            }
            let orientations = floats.as_chunks::<4>().0.iter().map(|&q| Quat::from_array(q)).collect();
            let valid = values(hand.valid, hand.valid_length)?.iter().map(|&b| b != 0).collect();
            Ok(Some(Hand { orientations, valid }))
        };
        let rotations = (!input.pose_rotations.is_null())
            .then(|| values(input.pose_rotations, input.pose_rotations_length).map(<[f32]>::to_vec))
            .transpose()?;
        let translation = (!input.pose_translation.is_null())
            .then(|| values(input.pose_translation, 3).map(Vec3::from_slice))
            .transpose()?;
        let weights = (!input.pose_weights.is_null())
            .then(|| values(input.pose_weights, input.pose_weights_length).map(<[f32]>::to_vec))
            .transpose()?;
        let pose = (rotations.is_some() || translation.is_some() || weights.is_some())
            .then_some(driver::Pose { rotations, translation, weights });
        let conversation = match input.conversation {
            GAUSSIAN_CONVERSATION_AUTO => None,
            GAUSSIAN_CONVERSATION_LISTENING => Some(Conversation::Listening),
            GAUSSIAN_CONVERSATION_SPEAKING => Some(Conversation::Speaking),
            GAUSSIAN_CONVERSATION_THINKING => Some(Conversation::Thinking),
            other => return Err(invalid(format_args!("unknown conversation state {other}"))),
        };
        Ok(Input {
            conversation,
            look: eye(input.look),
            time: input.time_seconds,
            face,
            gaze: [eye(input.left_eye), eye(input.right_eye)],
            hands: [hand(input.left_hand)?, hand(input.right_hand)?],
            pose,
        })
    }
}

/// Makes a new driver the rig's one writer. Until `gaussian_driver_detach` or
/// `gaussian_driver_destroy`, `gaussian_rig_commit_frame` returns `RigOwned`.
///
/// # Safety
/// `options` must be readable, and so must each of its arrays for its count. `out_driver` must be
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_driver_create(
    rig: u32,
    options: *const GaussianDriverOptions,
    out_driver: *mut *mut GaussianDriver,
) -> GaussianStatus {
    status(|| {
        let rig = self::rig(rig)?;
        // SAFETY: guaranteed by the caller.
        let options = unsafe { driver_options(&rig, options.as_ref().ok_or("options is null")?)? };
        let token = rig.attach(options)?;
        // SAFETY: guaranteed by the caller.
        unsafe { out_driver.write(Box::into_raw(Box::new(GaussianDriver { rig, token }))) };
        Ok(())
    })
}

/// Copies one input. The next frame rendered solves it.
///
/// # Safety
/// `driver` must come from `gaussian_driver_create` and not be destroyed. Every non-null pointer
/// in `input` must be readable for its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_driver_update(
    driver: *const GaussianDriver,
    input: *const GaussianDriverInput,
) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let (driver, input) = unsafe {
            (driver.as_ref().ok_or("driver is null")?, driver_input(input.as_ref().ok_or("input is null")?)?)
        };
        Ok(driver.rig.drive(driver.token, input)?)
    })
}

/// Returns the rig to neutral and forgets the last time.
///
/// # Safety
/// `driver` must come from `gaussian_driver_create` and not be destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_driver_reset(driver: *const GaussianDriver) -> GaussianStatus {
    status(|| {
        // SAFETY: guaranteed by the caller.
        let driver = unsafe { driver.as_ref() }.ok_or("driver is null")?;
        Ok(driver.rig.reset_driver(driver.token)?)
    })
}

/// Gives the rig back to `gaussian_rig_commit_frame`. Later calls on this driver return
/// `Released`. Calling it again does nothing.
///
/// # Safety
/// `driver` must come from `gaussian_driver_create` and not be destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_driver_detach(driver: *const GaussianDriver) {
    // SAFETY: guaranteed by the caller.
    if let Some(driver) = unsafe { driver.as_ref() } {
        release(|| driver.rig.detach(driver.token));
    }
}

/// Detaches and frees a driver. Null is ignored.
///
/// # Safety
/// `driver` must be null or come from `gaussian_driver_create`, and is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gaussian_driver_destroy(driver: *mut GaussianDriver) {
    if !driver.is_null() {
        // SAFETY: `gaussian_driver_create` made this pointer, and the caller gives it up.
        let driver = unsafe { Box::from_raw(driver) };
        release(|| driver.rig.detach(driver.token));
    }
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
        Ok(self::rig(rig)?.commit_frame(frame)?)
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

/// Sets the colour behind the splats, with straight alpha. Each component must be from 0 to 1;
/// otherwise nothing changes and the call returns `InvalidArgument`.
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
        view.set_background(color([red, green, blue, alpha])?);
        Ok(())
    };
    // SAFETY: guaranteed by the caller.
    unsafe { with_view(view, set) }
}

/// A straight-alpha colour with every component from 0 to 1.
fn color(components: [f32; 4]) -> Result<Vec4, Failure> {
    match components.iter().position(|c| !(0.0..=1.0).contains(c)) {
        Some(i) => Err(invalid(format_args!(
            "background {} must be from 0 to 1, not {}",
            ["red", "green", "blue", "alpha"][i],
            components[i]
        ))),
        None => Ok(Vec4::from_array(components)),
    }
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

#[cfg(test)]
mod tests {
    use std::{ffi::CStr, ptr};

    use super::*;
    use crate::testing::{CLOUD, head, manifest, rig_pack};

    fn last_error() -> String {
        // SAFETY: the pointer is valid until the next call on this thread.
        unsafe { CStr::from_ptr(gaussian_last_error()) }.to_string_lossy().into_owned()
    }

    fn plan(manifest: &[u8], target: u32, cap: Option<f64>) -> Result<*mut GaussianAvatarPlan, String> {
        let mut plan = ptr::null_mut();
        let cap = cap.as_ref().map_or(ptr::null(), ptr::from_ref);
        // SAFETY: every pointer refers to a live local.
        let status =
            unsafe { gaussian_avatar_plan(manifest.as_ptr(), manifest.len(), target, cap, &raw mut plan) };
        if status == GaussianStatus::Ok { Ok(plan) } else { Err(last_error()) }
    }

    fn asset(plan: *const GaussianAvatarPlan, asset: u32) -> Result<(String, u32), String> {
        let mut out = GaussianAsset { path: ptr::null(), bytes: 0 };
        // SAFETY: `plan` is live, and `out` is a live local.
        if unsafe { gaussian_avatar_plan_asset(plan, asset, &raw mut out) } != GaussianStatus::Ok {
            return Err(last_error());
        }
        // SAFETY: the path lives as long as the plan.
        Ok((unsafe { CStr::from_ptr(out.path) }.to_str().unwrap().to_owned(), out.bytes))
    }

    fn load(plan: *const GaussianAvatarPlan, splats: &[u8], rig: &[u8]) -> Result<GaussianAvatar, String> {
        let mut out = std::mem::MaybeUninit::<GaussianAvatar>::uninit();
        // SAFETY: `plan` is live, the slices are readable, and `out` is a live local.
        let status = unsafe {
            gaussian_avatar_plan_load(
                plan,
                splats.as_ptr(),
                splats.len(),
                rig.as_ptr(),
                rig.len(),
                out.as_mut_ptr(),
            )
        };
        if status != GaussianStatus::Ok {
            return Err(last_error());
        }
        // SAFETY: a successful call wrote it.
        Ok(unsafe { out.assume_init() })
    }

    #[test]
    fn avatars_load_bound_through_a_plan() {
        let pack = head();
        let json = serde_json::to_vec(&manifest(&pack)).unwrap();
        let plan = plan(&json, GAUSSIAN_TARGET_STANDALONE, None).unwrap();
        assert_eq!(asset(plan, GAUSSIAN_ASSET_SPLATS).unwrap(), ("splats.ply".into(), CLOUD.len() as u32));
        assert_eq!(asset(plan, GAUSSIAN_ASSET_RIG).unwrap(), ("rig.gnmpack".into(), pack.len() as u32));
        assert!(asset(plan, 2).unwrap_err().starts_with("[E_INVALID_ARGUMENT] unknown asset 2"));

        let avatar = load(plan, CLOUD, &pack).unwrap();
        // SAFETY: the plan is live and not used again.
        unsafe { gaussian_avatar_plan_release(plan) };
        assert_eq!(avatar.profile, GaussianProfile::HeadV4);
        assert_eq!((avatar.scene_info.splat_count, avatar.scene_info.sh_degree), (100, 3));
        assert_eq!((avatar.rig_info.expression_count, avatar.rig_info.joint_count), (68, 4));
        assert_eq!(avatar.binding.regions, 1 << GAUSSIAN_REGION_BUST);
        let mut stale = true;
        // SAFETY: `stale` is a live local.
        let status =
            unsafe { gaussian_scene_binding_is_stale(avatar.scene, avatar.binding.ticket, &raw mut stale) };
        assert_eq!((status, stale), (GaussianStatus::Ok, false));
        assert!(SCENES.get(avatar.scene).unwrap().is_attached_to(&RIGS.get(avatar.rig).unwrap()));
        gaussian_scene_release(avatar.scene);
        gaussian_rig_release(avatar.rig);
    }

    #[test]
    fn bundle_failures_carry_their_codes() {
        let pack = head();
        let json = serde_json::to_vec(&manifest(&pack)).unwrap();
        let expect = |result: Result<*mut GaussianAvatarPlan, String>, prefix: &str| {
            let message = result.unwrap_err();
            assert!(message.starts_with(prefix), "{message}");
        };
        expect(plan(b"{", GAUSSIAN_TARGET_STANDALONE, None), "[E_MANIFEST_INVALID] invalid manifest: ");
        expect(plan(&json, 3, None), "[E_INVALID_ARGUMENT] unknown target 3");
        expect(plan(&json, GAUSSIAN_TARGET_STANDALONE, Some(0.5)), "[E_INVALID_ARGUMENT] maxSplatCount");
        expect(
            plan(&json, GAUSSIAN_TARGET_STANDALONE, Some(50.0)),
            "[E_CLOUD_TOO_LARGE] 100 splats exceed the limit of 50",
        );

        let plan = plan(&json, GAUSSIAN_TARGET_VISION_OS_27, None).unwrap();
        let mut flipped = CLOUD.to_vec();
        flipped[0] ^= 1;
        assert_eq!(
            load(plan, &flipped, &pack).unwrap_err(),
            "[E_HASH_MISMATCH] splats.ply: SHA-256 does not match the manifest"
        );
        assert!(
            load(plan, CLOUD, &pack[1..]).unwrap_err().starts_with("[E_ASSET_READ] rig.gnmpack: received")
        );
        assert!(load(plan, CLOUD, &pack).is_ok_and(|avatar| {
            gaussian_scene_release(avatar.scene);
            gaussian_rig_release(avatar.rig);
            true
        }));
        // SAFETY: the plan is live and not used again.
        unsafe { gaussian_avatar_plan_release(plan) };

        let body_joints = rig_pack([0; 3], 383, 4);
        let json = serde_json::to_vec(&manifest(&body_joints)).unwrap();
        let other = self::plan(&json, GAUSSIAN_TARGET_STANDALONE, None).unwrap();
        assert!(
            load(other, CLOUD, &body_joints)
                .unwrap_err()
                .starts_with("[E_PROFILE_UNSUPPORTED] a rig with 383")
        );
        // SAFETY: the plan is live and not used again.
        unsafe { gaussian_avatar_plan_release(other) };
    }

    fn options() -> GaussianDriverOptions {
        GaussianDriverOptions {
            speech: ptr::null(),
            speech_length: 0,
            speech_frames_per_second: 0.0,
            hand_bindings: ptr::null(),
            hand_binding_count: 0,
            targets: ptr::null(),
            target_count: 0,
            target_names: ptr::null(),
            idle: 0,
            idle_seed: 0,
            openxr_face: 0,
        }
    }

    fn input(time_seconds: f64) -> GaussianDriverInput {
        GaussianDriverInput {
            time_seconds,
            face_weights: ptr::null(),
            face_weights_length: 0,
            face_tracked: ptr::null(),
            face_tracked_length: 0,
            left_eye: ptr::null(),
            right_eye: ptr::null(),
            left_hand: ptr::null(),
            right_hand: ptr::null(),
            pose_rotations: ptr::null(),
            pose_rotations_length: 0,
            pose_translation: ptr::null(),
            pose_weights: ptr::null(),
            pose_weights_length: 0,
            conversation: GAUSSIAN_CONVERSATION_AUTO,
            look: ptr::null(),
        }
    }

    fn create(rig: u32, options: &GaussianDriverOptions) -> Result<*mut GaussianDriver, String> {
        let mut driver = ptr::null_mut();
        // SAFETY: every pointer refers to a live local.
        let status = unsafe { gaussian_driver_create(rig, options, &raw mut driver) };
        if status == GaussianStatus::Ok { Ok(driver) } else { Err(last_error()) }
    }

    fn update(driver: *const GaussianDriver, input: &GaussianDriverInput) -> Result<(), String> {
        // SAFETY: the driver is live and every pointer in `input` refers to a live local.
        let status = unsafe { gaussian_driver_update(driver, input) };
        if status == GaussianStatus::Ok { Ok(()) } else { Err(last_error()) }
    }

    #[test]
    fn drivers_own_their_rig_through_the_abi() {
        let rig = RIGS
            .insert(Rig::from_pack(&crate::testing::named_rig_pack([0; 3], 2, &["root", "index"])).unwrap());
        let speech = [0.25f32, 0.5];
        let name = c"index";
        let binding = GaussianHandBinding {
            joint: name.as_ptr(),
            side: GAUSSIAN_SIDE_RIGHT,
            source: 7,
            parent: 6,
            rest: [0.0, 0.0, 0.0, 1.0],
            basis: [0.0, 0.0, 0.0, 1.0],
        };
        let driver = create(
            rig,
            &GaussianDriverOptions {
                speech: speech.as_ptr(),
                speech_length: 2,
                speech_frames_per_second: 0.5,
                hand_bindings: &raw const binding,
                hand_binding_count: 1,
                ..options()
            },
        )
        .unwrap();
        assert!(create(rig, &options()).unwrap_err().starts_with("[E_RIG_OWNED]"));
        let frame = GaussianRigFrame {
            expression: speech.as_ptr(),
            expression_length: 2,
            rotations: ptr::null(),
            rotations_length: 0,
            translation: ptr::null(),
        };
        // SAFETY: the frame's arrays are live locals.
        assert_eq!(unsafe { gaussian_rig_commit_frame(rig, &raw const frame) }, GaussianStatus::RigOwned);

        let mut orientations = [0.0f32, 0.0, 0.0, 1.0].repeat(driver::XR_HAND_JOINTS);
        orientations[7 * 4..7 * 4 + 4].copy_from_slice(&[0.0, 0.0, 0.5f32.sin(), 0.5f32.cos()]);
        let valid = [1u8; driver::XR_HAND_JOINTS];
        let hand = GaussianHand {
            orientations: orientations.as_ptr(),
            orientations_length: orientations.len(),
            valid: valid.as_ptr(),
            valid_length: valid.len(),
        };
        update(driver, &GaussianDriverInput { right_hand: &raw const hand, ..input(1.0) }).unwrap();
        let pose = RIGS.get(rig).unwrap();
        let solved = pose.evaluated();
        assert_eq!(solved.state.vertices()[0].x, 0.75, "both speech channels move vertex 0");
        drop(solved);

        assert!(
            update(driver, &input(0.5)).unwrap_err().starts_with("[E_TIME_REWOUND] time went back from 1 s")
        );
        assert!(
            update(driver, &GaussianDriverInput { left_hand: &raw const hand, ..input(2.0) })
                .unwrap_err()
                .starts_with("[E_INVALID_ARGUMENT] hands.left needs handBindings")
        );
        // SAFETY: the driver is live.
        assert_eq!(unsafe { gaussian_driver_reset(driver) }, GaussianStatus::Ok);
        update(driver, &input(0.0)).unwrap();
        // SAFETY: the driver is live.
        unsafe { gaussian_driver_detach(driver) };
        assert!(update(driver, &input(0.0)).unwrap_err().starts_with("[E_RELEASED]"));
        // SAFETY: the frame's arrays are live locals.
        assert_eq!(unsafe { gaussian_rig_commit_frame(rig, &raw const frame) }, GaussianStatus::Ok);
        // SAFETY: the driver came from `gaussian_driver_create` and is not used again.
        unsafe { gaussian_driver_destroy(driver) };
        gaussian_rig_release(rig);
    }

    #[test]
    fn backgrounds_are_checked_colours() {
        assert_eq!(color([0.0, 0.5, 1.0, 0.25]).unwrap(), Vec4::new(0.0, 0.5, 1.0, 0.25));
        for (components, name) in [
            ([1.5, 0.0, 0.0, 1.0], "red"),
            ([0.0, 0.0, f32::NAN, 1.0], "blue"),
            ([0.0, 0.0, 0.0, -0.1], "alpha"),
        ] {
            let failure = color(components).unwrap_err();
            assert_eq!(failure.status, GaussianStatus::InvalidArgument);
            assert!(
                failure.message.contains(&format!("background {name} must be from 0 to 1")),
                "{}",
                failure.message
            );
        }
    }

    #[test]
    fn idle_options_and_conversation_cross_the_abi() {
        let rig = RIGS.insert(Rig::from_pack(&crate::testing::named_rig_pack([0; 3], 2, &["root"])).unwrap());
        let delta = [1.0f32, 0.0];
        let name = c"eyes_closed_l";
        let names = [name.as_ptr()];
        let idle = GaussianDriverOptions {
            targets: delta.as_ptr(),
            target_count: 1,
            target_names: names.as_ptr(),
            idle: 1,
            idle_seed: 9,
            ..options()
        };
        let openxr = GaussianDriverOptions { openxr_face: 1, ..idle };
        assert!(create(rig, &openxr).unwrap_err().starts_with("[E_INVALID_ARGUMENT] an OpenXR face has 68"));
        let unnamed = GaussianDriverOptions { target_names: ptr::null(), ..idle };
        assert!(create(rig, &unnamed).unwrap_err().starts_with("[E_INVALID_ARGUMENT]"));
        let driver = create(rig, &idle).unwrap();
        let look = GaussianEye { yaw: 0.2, pitch: 0.0 };
        let mut blinked = false;
        for frame in 0..60 * 30 {
            let input = GaussianDriverInput {
                conversation: GAUSSIAN_CONVERSATION_LISTENING,
                look: &raw const look,
                ..input(f64::from(frame) / 60.0)
            };
            update(driver, &input).unwrap();
            blinked |= RIGS.get(rig).unwrap().evaluated().state.vertices()[0].x > 0.99;
        }
        assert!(blinked, "idle blinks reach the rig through the named target");
        let unknown = GaussianDriverInput { conversation: 7, ..input(31.0) };
        assert!(
            update(driver, &unknown)
                .unwrap_err()
                .starts_with("[E_INVALID_ARGUMENT] unknown conversation state 7")
        );
        // SAFETY: the driver came from `gaussian_driver_create` and is not used again.
        unsafe { gaussian_driver_destroy(driver) };
        gaussian_rig_release(rig);
    }
}
