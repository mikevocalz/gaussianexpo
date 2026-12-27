//! Checks rendered pixels against closed-form values.
//!
//! These tests need a Vulkan or Metal device. Mesa's lavapipe is enough.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use gaussian_core::{
    Camera, GaussianCloud, GaussianSplat,
    glam::{Mat4, Quat, Vec3},
};
use gaussian_render::{Image, ImageRenderer};

const SIZE: u32 = 129;
const CENTER: u32 = SIZE / 2;
const DISTANCE: f32 = 4.0;
/// Pixels per metre at the origin, for the 90 degree camera below.
const PIXELS_PER_METRE: f32 = SIZE as f32 / 2.0 / DISTANCE;
const PIXEL_VARIANCE: f32 = 0.3;
const CLEAR: [f32; 4] = [0.0; 4];

fn camera(eye: Vec3) -> Camera {
    Camera::look_at(eye, Vec3::ZERO, Vec3::Y, FRAC_PI_2, 1.0, 0.1, 100.0).unwrap()
}

fn front() -> Camera {
    camera(Vec3::new(0.0, 0.0, DISTANCE))
}

fn splat(position: Vec3, color: Vec3) -> GaussianSplat {
    GaussianSplat {
        position: position.to_array(),
        scale: [0.3; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
        opacity: 1.0,
        color_dc: GaussianSplat::dc_from_color(color),
    }
}

fn render(splats: &[GaussianSplat], camera: &Camera, background: [f32; 4]) -> Image {
    let mut cloud = GaussianCloud::default();
    for splat in splats {
        cloud.push(*splat, &[]).unwrap();
    }
    let mut renderer = ImageRenderer::new().unwrap();
    renderer.renderer().set_cloud(&cloud).unwrap();
    renderer.render(SIZE, SIZE, camera, background).unwrap()
}

fn assert_near(actual: [u8; 4], expected: [f32; 4]) {
    for (actual, expected) in actual.into_iter().zip(expected) {
        assert!((f32::from(actual) - expected * 255.0).abs() <= 2.0, "{actual} is not {}", expected * 255.0);
    }
}

#[test]
fn a_splat_falls_off_as_a_gaussian() {
    let color = Vec3::new(1.0, 0.5, 0.25);
    let image = render(&[GaussianSplat { opacity: 0.8, ..splat(Vec3::ZERO, color) }], &front(), CLEAR);
    let variance = (0.3 * PIXELS_PER_METRE).powi(2) + PIXEL_VARIANCE;
    for pixels in 0..10_u32 {
        let alpha = 0.8 * (-0.5 * (pixels as f32).powi(2) / variance).exp();
        let expected = (color * alpha).extend(alpha).to_array();
        assert_near(image.pixel(CENTER + pixels, CENTER), expected);
        assert_near(image.pixel(CENTER, CENTER - pixels), expected);
    }
}

#[test]
fn anisotropic_splats_turn_with_their_rotation() {
    let tilted = GaussianSplat {
        scale: [0.6, 0.05, 0.05],
        rotation: Quat::from_rotation_z(FRAC_PI_4).to_array(),
        ..splat(Vec3::ZERO, Vec3::ONE)
    };
    let image = render(&[tilted], &front(), CLEAR);
    // Engine space has Y up, so a positive turn points to the top right.
    let along = 8.0_f32 * std::f32::consts::SQRT_2;
    let expected = (-0.5 * along.powi(2) / ((0.6 * PIXELS_PER_METRE).powi(2) + PIXEL_VARIANCE)).exp();
    assert_near(image.pixel(CENTER + 8, CENTER - 8), [expected; 4]);
    assert_eq!(image.pixel(CENTER + 8, CENTER + 8), [0; 4]);
}

#[test]
fn nearer_splats_cover_farther_ones_in_any_file_order() {
    let near = splat(Vec3::new(0.0, 0.0, 1.0), Vec3::X);
    let far = splat(Vec3::new(0.0, 0.0, -1.0), Vec3::Y);
    for splats in [[near, far], [far, near]] {
        assert_near(render(&splats, &front(), CLEAR).pixel(CENTER, CENTER), [1.0, 0.0, 0.0, 1.0]);
        let behind = camera(Vec3::new(0.0, 0.0, -DISTANCE));
        assert_near(render(&splats, &behind, CLEAR).pixel(CENTER, CENTER), [0.0, 1.0, 0.0, 1.0]);
    }
}

#[test]
fn translucent_splats_blend_over_the_background() {
    let half = GaussianSplat { opacity: 0.5, ..splat(Vec3::ZERO, Vec3::X) };
    let image = render(&[half], &front(), [0.0, 0.0, 1.0, 1.0]);
    assert_near(image.pixel(CENTER, CENTER), [0.5, 0.0, 0.5, 1.0]);
    assert_near(image.pixel(0, 0), [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn off_centre_projections_shift_the_image() {
    let mut camera = front();
    // Moves the principal point right by a quarter of the image, as for a headset eye.
    camera.projection = Mat4::from_translation(Vec3::new(0.5, 0.0, 0.0)) * camera.projection;
    let image = render(&[splat(Vec3::ZERO, Vec3::ONE)], &camera, CLEAR);
    let shifted = CENTER + SIZE / 4;
    assert_near(image.pixel(shifted, CENTER), [1.0; 4]);
    let variance = (0.3 * PIXELS_PER_METRE).powi(2) + PIXEL_VARIANCE;
    assert!(
        f32::from(image.pixel(CENTER, CENTER)[3]) < 255.0 * (-0.5 * 31.0_f32.powi(2) / variance).exp() + 1.0
    );
}

#[test]
fn view_dependent_colour_follows_the_splat_when_it_turns() {
    let mut cloud = GaussianCloud::with_capacity(1, 1);
    // Only the X coefficient of the red channel, so red changes with the direction along X.
    let mut sh_rest = [0.0; 9];
    sh_rest[6] = 0.6;
    cloud.push(splat(Vec3::ZERO, Vec3::splat(0.5)), &sh_rest).unwrap();
    let mut renderer = ImageRenderer::new().unwrap();
    renderer.renderer().set_cloud(&cloud).unwrap();
    let mut red = |eye: Vec3| renderer.render(SIZE, SIZE, &camera(eye), CLEAR).unwrap().pixel(CENTER, CENTER);
    let change = 0.6 * 0.488_602_5;
    assert_near(red(Vec3::X * DISTANCE), [0.5 + change, 0.5, 0.5, 1.0]);
    assert_near(red(Vec3::NEG_X * DISTANCE), [0.5 - change, 0.5, 0.5, 1.0]);
    assert_near(red(Vec3::Z * DISTANCE), [0.5, 0.5, 0.5, 1.0]);

    // Turning the splat a quarter turn about Y carries its +X highlight to -Z.
    renderer.renderer().update_instances(|instances| {
        instances[0].rotation = Quat::from_rotation_y(FRAC_PI_2).to_array();
    });
    let image = renderer.render(SIZE, SIZE, &camera(Vec3::NEG_Z * DISTANCE), CLEAR).unwrap();
    assert_near(image.pixel(CENTER, CENTER), [0.5 + change, 0.5, 0.5, 1.0]);
}

#[test]
fn an_empty_cloud_draws_the_background() {
    let image = render(&[], &front(), [1.0, 1.0, 1.0, 0.5]);
    assert_near(image.pixel(CENTER, CENTER), [0.5; 4]);
}

#[test]
fn clearing_a_drawn_cloud_and_loading_again_reuses_the_renderer() {
    let mut cloud = GaussianCloud::default();
    cloud.push(splat(Vec3::ZERO, Vec3::X), &[]).unwrap();
    let mut renderer = ImageRenderer::new().unwrap();
    renderer.renderer().set_cloud(&cloud).unwrap();
    let before = renderer.render(SIZE, SIZE, &front(), CLEAR).unwrap();
    assert_near(before.pixel(CENTER, CENTER), [1.0, 0.0, 0.0, 1.0]);

    renderer.renderer().set_cloud(&GaussianCloud::default()).unwrap();
    let cleared = renderer.render(SIZE, SIZE, &front(), CLEAR).unwrap();
    assert!(cleared.pixels.iter().all(|&byte| byte == 0));

    renderer.renderer().set_cloud(&cloud).unwrap();
    let restored = renderer.render(SIZE, SIZE, &front(), CLEAR).unwrap();
    assert_eq!(restored, before);
}
