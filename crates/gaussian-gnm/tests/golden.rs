//! Compares the evaluator with values that Google's evaluator produced.
//!
//! These tests need the published weights. See `fixtures/README.md`.
#![cfg(feature = "npz")]

use std::{env, fs::File, sync::LazyLock};

use gaussian_core::glam::Vec3;
use gaussian_gnm::{GnmModel, GnmState, Region};

static BODY: LazyLock<GnmModel> = LazyLock::new(|| {
    let path = env::var("GNM_BODY_NPZ").expect("set GNM_BODY_NPZ to the path of gnm_body.npz");
    GnmModel::from_npz(File::open(path).unwrap()).unwrap()
});

struct Case {
    identity: Vec<f32>,
    expression: Vec<f32>,
    rotations: Vec<f32>,
    translation: Vec3,
    vertices: Vec<Vec3>,
}

fn golden() -> (usize, Vec<Case>) {
    let bytes = include_bytes!("fixtures/golden.bin");
    let (header, values) = bytes.split_at(8);
    let header = header.as_chunks().0.iter().copied().map(u32::from_le_bytes).collect::<Vec<_>>();
    let [count, stride] = [header[0] as usize, header[1] as usize];
    let mut values = values.as_chunks().0.iter().copied().map(f32::from_le_bytes);
    let mut take = |n: usize| values.by_ref().take(n).collect::<Vec<_>>();
    let vectors = |v: Vec<f32>| v.as_chunks().0.iter().copied().map(Vec3::from).collect::<Vec<_>>();
    let cases = (0..count)
        .map(|_| Case {
            identity: take(352),
            expression: take(383),
            rotations: take(64 * 3),
            translation: vectors(take(3))[0],
            vertices: vectors(take(37_105_usize.div_ceil(stride) * 3)),
        })
        .collect();
    (stride, cases)
}

fn evaluate(model: &GnmModel, case: &Case) -> GnmState {
    let mut state = GnmState::new(model);
    state.set_identity(model, &case.identity).unwrap();
    state.set_expression(model, &case.expression).unwrap();
    state.set_rotations(model, &case.rotations).unwrap();
    state.set_translation(model, case.translation).unwrap();
    state.evaluate(model);
    state
}

#[test]
#[ignore = "needs GNM_BODY_NPZ"]
fn matches_google_within_ten_micrometres() {
    let (stride, cases) = golden();
    for (index, case) in cases.iter().enumerate() {
        let state = evaluate(&BODY, case);
        let error = state
            .vertices()
            .iter()
            .step_by(stride)
            .zip(&case.vertices)
            .map(|(actual, expected)| actual.distance(*expected))
            .fold(0.0, f32::max);
        println!("case {index}: largest error {:.2} um", error * 1e6);
        assert!(error < 1e-5, "case {index}: {error} m");
    }
}

#[test]
#[ignore = "needs GNM_BODY_NPZ"]
fn a_baked_identity_gives_the_same_mesh() {
    let mut case = golden().1.pop().unwrap();
    let expected = evaluate(&BODY, &case);
    let baked = BODY.clone().with_baked_identity(&std::mem::take(&mut case.identity)).unwrap();
    assert_eq!(evaluate(&baked, &case).vertices(), expected.vertices());
}

#[test]
#[ignore = "needs GNM_BODY_NPZ"]
fn the_persona_crop_moves_exactly_like_the_full_body() {
    let persona = GnmModel::from_pack(&BODY.cropped_to_persona().to_pack()).unwrap();
    assert!(persona.vertex_count() < BODY.vertex_count());
    assert_eq!(persona.expression_len(), 383);
    for region in Region::ALL {
        assert!(persona.regions().contains(&region), "{region:?}");
    }

    let rest = GnmState::new(&BODY);
    let mut remaining = rest.rest_vertices().iter().enumerate();
    let kept: Vec<usize> = GnmState::new(&persona)
        .rest_vertices()
        .iter()
        .map(|vertex| remaining.find(|(_, other)| *other == vertex).expect("vertex order is kept").0)
        .collect();

    let case = golden().1.pop().unwrap();
    let (body, persona) = (evaluate(&BODY, &case), evaluate(&persona, &case));
    for (vertex, index) in persona.vertices().iter().zip(kept) {
        assert_eq!(*vertex, body.vertices()[index]);
    }
}
