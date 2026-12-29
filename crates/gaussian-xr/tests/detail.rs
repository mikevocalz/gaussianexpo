//! Verify full-basis detail and the tracking-only fallback.

use gaussian_xr::{ANDROID_XR_BLENDSHAPE_COUNT, CanonicalFaceFrame, OpenXrToGnmProjection};

#[test]
fn detail_is_independent_of_tracking_and_never_drifts() {
    let mut matrix = vec![0.0; ANDROID_XR_BLENDSHAPE_COUNT * 383];
    matrix[67 * 383 + 382] = 2.0;
    let projection = OpenXrToGnmProjection::from_row_major(matrix, 383).unwrap();
    let mut face = CanonicalFaceFrame::neutral();
    face.blendshapes[67] = 0.5;
    let mut output = [0.0; 383];
    for index in 0..383 {
        let mut detail = [0.0; 383];
        detail[index] = -0.25;
        projection.project_into(&face, Some(&detail), &mut output).unwrap();
        let mut expected = projection.project(&face);
        expected[index] -= 0.25;
        assert_eq!(output.as_slice(), expected);
    }
    let previous = output;
    assert!(projection.project_into(&face, Some(&[f32::NAN; 383]), &mut output).is_err());
    assert!(projection.project_into(&face, Some(&[0.0; 68]), &mut output).is_err());
    assert!(projection.project_into(&face, None, &mut output[..68]).is_err());
    assert_eq!(output.as_slice(), previous.as_slice());
    projection.project_into(&face, None, &mut output).unwrap();
    assert_eq!(output.as_slice(), projection.project(&face));
}
