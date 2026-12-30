//! Uses the C ABI the way native code does, mistakes included.

use std::{ffi::CStr, ptr};

use gaussian_engine::{
    export::{WorldPlacement, WorldSplat},
    ffi::*,
};

const SPZ: &[u8] = include_bytes!("../../gaussian-io/tests/fixtures/v4.spz");

fn last_error() -> String {
    // SAFETY: the pointer is valid until the next call on this thread.
    unsafe { CStr::from_ptr(gaussian_last_error()) }.to_str().unwrap().to_owned()
}

fn load(bytes: &[u8], format: u32) -> Result<(u32, GaussianSceneInfo), String> {
    let (mut scene, mut info) = (0, GaussianSceneInfo::default());
    // SAFETY: every pointer refers to a live local.
    let status = unsafe {
        gaussian_scene_load(
            bytes.as_ptr(),
            bytes.len(),
            format,
            GAUSSIAN_AXES_Y_UP,
            &raw mut scene,
            &raw mut info,
        )
    };
    if status == GaussianStatus::Ok { Ok((scene, info)) } else { Err(last_error()) }
}

#[test]
fn scenes_report_what_was_decoded() {
    let (scene, info) = load(SPZ, GAUSSIAN_FORMAT_AUTO).unwrap();
    assert_ne!(scene, 0);
    assert_eq!((info.splat_count, info.skipped_count, info.sh_degree), (100, 0, 3));
    assert!((0..3).all(|axis| info.min[axis] < info.max[axis]));
    gaussian_scene_release(scene);
}

#[test]
fn released_scenes_are_errors_and_numbers_are_not_reused() {
    let (first, _) = load(SPZ, GAUSSIAN_FORMAT_SPZ).unwrap();
    gaussian_scene_release(first);
    gaussian_scene_release(first);
    let (second, _) = load(SPZ, GAUSSIAN_FORMAT_SPZ).unwrap();
    assert_ne!(first, second);
    let status = gaussian_scene_set_region_opacity(first, 1, GAUSSIAN_REGION_BUST, 0.5);
    assert_eq!(
        (status, last_error().as_str()),
        (GaussianStatus::Released, "[E_RELEASED] scene was already released")
    );
    let status = gaussian_scene_set_region_opacity(second, 1, GAUSSIAN_REGION_BUST, 0.5);
    assert_eq!(
        (status, last_error().as_str()),
        (GaussianStatus::BindingStale, "[E_BINDING_STALE] the binding is stale: bind the scene again")
    );
    assert_eq!(gaussian_scene_set_region_opacity(second, 1, 9, 0.5), GaussianStatus::InvalidArgument);
    let mut stale = false;
    // SAFETY: `stale` is a live local.
    assert_eq!(unsafe { gaussian_scene_binding_is_stale(second, 1, &raw mut stale) }, GaussianStatus::Ok);
    assert!(stale, "an unbound scene has no fresh binding");
    gaussian_scene_release(second);
}

#[test]
fn bad_input_is_described() {
    let unrecognized = load(b"not a splat file", GAUSSIAN_FORMAT_AUTO).unwrap_err();
    assert!(
        unrecognized.starts_with("[E_FILE_INVALID] ") && unrecognized.contains("unrecognized"),
        "{unrecognized}"
    );
    let truncated = load(&SPZ[..50], GAUSSIAN_FORMAT_AUTO).unwrap_err();
    assert!(truncated.starts_with("[E_FILE_INVALID] ") && truncated.contains("truncated"), "{truncated}");
    assert_eq!(load(SPZ, 42).unwrap_err(), "[E_INVALID_ARGUMENT] unknown format 42");

    let (mut rig, mut info) = (0, GaussianRigInfo::default());
    // SAFETY: the null data has a length that the function rejects before reading.
    let status = unsafe { gaussian_rig_load(ptr::null(), 10, &raw mut rig, &raw mut info) };
    assert_eq!(
        (status, last_error().as_str()),
        (GaussianStatus::InvalidArgument, "[E_INVALID_ARGUMENT] data is null")
    );

    // SAFETY: every pointer refers to a live local.
    let status = unsafe { gaussian_rig_load(b"GNMP".as_ptr(), 4, &raw mut rig, &raw mut info) };
    assert_eq!(status, GaussianStatus::FileInvalid);
    assert!(last_error().starts_with("[E_FILE_INVALID] "), "{}", last_error());
}

#[test]
fn every_failure_status_has_a_distinct_code() {
    let statuses = [
        GaussianStatus::InvalidArgument,
        GaussianStatus::FileInvalid,
        GaussianStatus::Released,
        GaussianStatus::GpuLost,
        GaussianStatus::Internal,
        GaussianStatus::BindingStale,
        GaussianStatus::RegionUnavailable,
        GaussianStatus::ManifestInvalid,
        GaussianStatus::AssetRead,
        GaussianStatus::HashMismatch,
        GaussianStatus::CloudTooLarge,
        GaussianStatus::ProfileUnsupported,
        GaussianStatus::RigOwned,
        GaussianStatus::TimeRewound,
    ];
    let codes: Vec<&str> = statuses.iter().map(|status| status.code()).collect();
    assert_eq!(
        codes,
        [
            "E_INVALID_ARGUMENT",
            "E_FILE_INVALID",
            "E_RELEASED",
            "E_GPU_LOST",
            "E_INTERNAL",
            "E_BINDING_STALE",
            "E_REGION_UNAVAILABLE",
            "E_MANIFEST_INVALID",
            "E_ASSET_READ",
            "E_HASH_MISMATCH",
            "E_CLOUD_TOO_LARGE",
            "E_PROFILE_UNSUPPORTED",
            "E_RIG_OWNED",
            "E_TIME_REWOUND"
        ]
    );
    assert_eq!(GaussianStatus::Ok.code(), "");
}

#[test]
fn null_views_are_errors() {
    // SAFETY: every function accepts a null view.
    unsafe {
        assert_eq!(gaussian_view_render(ptr::null_mut()), GaussianFrame::Failed);
        assert!(last_error().starts_with("[E_INVALID_ARGUMENT] "), "{}", last_error());
        assert_eq!(gaussian_view_resize(ptr::null_mut(), 1, 1), GaussianStatus::InvalidArgument);
        gaussian_view_destroy(ptr::null_mut());
    }
}

#[test]
fn an_export_writes_world_splats_and_keeps_its_scene_alive() {
    let (scene, info) = load(SPZ, GAUSSIAN_FORMAT_SPZ).unwrap();
    let (mut export, mut count) = (ptr::null_mut(), 0);
    // SAFETY: every pointer refers to a live local.
    assert_eq!(unsafe { gaussian_export_create(scene, &raw mut export, &raw mut count) }, GaussianStatus::Ok);
    assert_eq!(count, info.splat_count);
    gaussian_scene_release(scene);

    let mut out = vec![WorldSplat::default(); count as usize];
    let full = out.len();
    let placement = WorldPlacement { position: [0.0, 1.5, -1.5], scale: 1.0, rotation: [0.0, 0.0, 0.0, 1.0] };
    let mut written = false;
    let write = |export, out: &mut [WorldSplat], capacity, written: &mut bool| {
        // SAFETY: `out` holds `capacity` splats or more, and the export is live.
        unsafe { gaussian_export_write(export, &raw const placement, out.as_mut_ptr(), capacity, written) }
    };
    assert_eq!(write(export, &mut out, full, &mut written), GaussianStatus::Ok);
    assert!(written, "a released scene stays alive while it is exported");
    let offset = [0.0, 1.5, -1.5];
    let inside = |splat: &WorldSplat| {
        (0..3).all(|axis| {
            let p = splat.position[axis] - offset[axis];
            info.min[axis] - 1e-4 <= p && p <= info.max[axis] + 1e-4
        })
    };
    assert!(out.iter().all(inside), "every splat moves by the placement");
    assert_eq!(write(export, &mut out, full, &mut written), GaussianStatus::Ok);
    assert!(!written, "an unchanged scene and placement write nothing");
    // SAFETY: the export is live.
    unsafe { gaussian_export_invalidate(export) };
    assert_eq!(write(export, &mut out, full, &mut written), GaussianStatus::Ok);
    assert!(written);

    assert_eq!(write(export, &mut out, full - 1, &mut written), GaussianStatus::InvalidArgument);
    assert_eq!(
        last_error(),
        format!("[E_INVALID_ARGUMENT] the output holds {} splats but the scene has {count}", count - 1)
    );
    // SAFETY: a null export is an error, not a crash.
    let status = unsafe {
        gaussian_export_write(ptr::null_mut(), ptr::null(), out.as_mut_ptr(), out.len(), &raw mut written)
    };
    assert_eq!(status, GaussianStatus::InvalidArgument);
    let mut bytes = vec![0u8; (count as usize + 1) * size_of::<WorldSplat>()];
    #[expect(clippy::cast_ptr_alignment, reason = "the library must refuse a misaligned buffer")]
    let misaligned = bytes.as_mut_ptr().wrapping_add(1).cast::<WorldSplat>();
    // SAFETY: the export is live; a misaligned buffer is refused before it is touched.
    let status =
        unsafe { gaussian_export_write(export, ptr::null(), misaligned, count as usize, &raw mut written) };
    assert_eq!(
        (status, last_error().as_str()),
        (GaussianStatus::InvalidArgument, "[E_INVALID_ARGUMENT] out is null or misaligned")
    );
    assert!(bytes.iter().all(|byte| *byte == 0));
    // SAFETY: the export is live, and given up here.
    unsafe { gaussian_export_destroy(export) };

    let (mut stale, mut count) = (ptr::null_mut(), 0);
    // SAFETY: every pointer refers to a live local.
    let status = unsafe { gaussian_export_create(scene, &raw mut stale, &raw mut count) };
    assert_eq!(
        (status, last_error().as_str()),
        (GaussianStatus::Released, "[E_RELEASED] scene was already released")
    );
}
