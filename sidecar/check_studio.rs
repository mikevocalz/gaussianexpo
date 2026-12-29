// CI copies this test into gaussian-engine after generating the tiny fixture.
use gaussian_core::SourceAxes;
use gaussian_gnm::{Alignment, GnmModel, GnmState, SurfaceBinding};
use gaussian_io::{Format, decode};
use std::fs::read;

#[test]
fn head_studio() {
    let dir = std::path::Path::new(env!("STUDIO_FIXTURE"));
    let model = GnmModel::from_pack(&read(dir.join("bundle/rig.gnmpack")).unwrap()).unwrap();
    assert_eq!(model.identity_len(), 0);
    assert_eq!(model.expression_len(), 68);
    for (path, format) in [("bundle/splats.ply", Format::Ply), ("head.splat", Format::Splat)] {
        let decoded = decode(&read(dir.join(path)).unwrap(), Some(format), SourceAxes::YUp).unwrap();
        assert_eq!((decoded.cloud.len(), decoded.skipped), (1024, 0));
        let mut state = GnmState::new(&model);
        state.evaluate(&model);
        let binding = SurfaceBinding::new(&decoded.cloud, &model, state.rest_vertices(), Alignment::default()).unwrap();
        assert!(binding.max_distance() < 0.0001);
        let mut weights = [0.0; 68];
        weights[24] = 1.0;
        state.set_expression(&model, &weights).unwrap();
        state.evaluate(&model);
        assert!((state.vertices()[0].y - 0.197).abs() < 1e-5);
        assert_eq!(binding.placements(&model, state.vertices()).flatten().count(), 1024);
    }
}
