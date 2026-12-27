// Projects each Gaussian to a screen-space ellipse, after Kerbl et al., "3D Gaussian
// Splatting for Real-Time Radiance Field Rendering" (2023).

struct View {
    view: mat4x4f,
    projection: mat4x4f,
    eye: vec3f,
    sh_degree: u32,
    viewport: vec2f,
    sh_stride: u32,
}

struct Instance {
    position: vec3f,
    opacity: f32,
    rotation: vec4f,
    scale: vec3f,
}

struct Material {
    // Rotation that the view-dependent colour was captured in.
    rotation: vec4f,
    color: vec3f,
}

@group(0) @binding(0) var<uniform> frame: View;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> materials: array<Material>;
@group(0) @binding(3) var<storage, read> sh_rest: array<u32>;
@group(0) @binding(4) var<storage, read> order: array<u32>;

struct Varyings {
    @builtin(position) position: vec4f,
    // Distance from the center in units of sqrt(2) standard deviations.
    @location(0) offset: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
}

// exp(-4) is below one 8-bit step for all but the most opaque splats.
const EXTENT = 2.0;
// Screen-space variance that keeps splats at least about a pixel wide.
const PIXEL_VARIANCE = 0.3;
const MAX_RADIUS = 1024.0;

fn rotate(q: vec4f, v: vec3f) -> vec3f {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

fn multiply(a: vec4f, b: vec4f) -> vec4f {
    return vec4f(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

fn half_at(index: u32) -> f32 {
    return unpack2x16float(sh_rest[index / 2u])[index % 2u];
}

fn coefficient(splat: u32, index: u32) -> vec3f {
    let at = splat * frame.sh_stride * 2u + index * 3u;
    return vec3f(half_at(at), half_at(at + 1u), half_at(at + 2u));
}

// Real spherical harmonics with the signs and order that 3DGS trains.
fn view_dependent_color(splat: u32, d: vec3f) -> vec3f {
    var color = vec3f(0.0);
    if frame.sh_degree >= 1u {
        color += 0.48860251 * (d.z * coefficient(splat, 1u) - d.y * coefficient(splat, 0u) - d.x * coefficient(splat, 2u));
    }
    if frame.sh_degree >= 2u {
        color += 1.09254843 * (d.x * d.y * coefficient(splat, 3u) - d.y * d.z * coefficient(splat, 4u) - d.x * d.z * coefficient(splat, 6u));
        color += 0.31539157 * (3.0 * d.z * d.z - 1.0) * coefficient(splat, 5u);
        color += 0.54627422 * (d.x * d.x - d.y * d.y) * coefficient(splat, 7u);
    }
    if frame.sh_degree >= 3u {
        let xx = d.x * d.x;
        let yy = d.y * d.y;
        let zz = d.z * d.z;
        color -= 0.59004359 * d.y * (3.0 * xx - yy) * coefficient(splat, 8u);
        color += 2.89061144 * d.x * d.y * d.z * coefficient(splat, 9u);
        color -= 0.45704580 * d.y * (5.0 * zz - 1.0) * coefficient(splat, 10u);
        color += 0.37317633 * d.z * (5.0 * zz - 3.0) * coefficient(splat, 11u);
        color -= 0.45704580 * d.x * (5.0 * zz - 1.0) * coefficient(splat, 12u);
        color += 1.44530572 * d.z * (xx - yy) * coefficient(splat, 13u);
        color -= 0.59004359 * d.x * (xx - 3.0 * yy) * coefficient(splat, 14u);
    }
    return color;
}

@vertex
fn vertex(@builtin(vertex_index) corner: u32, @builtin(instance_index) slot: u32) -> Varyings {
    var out: Varyings;
    // A position outside the clip volume removes the splat.
    out.position = vec4f(0.0, 0.0, 2.0, 1.0);

    let index = order[slot];
    let splat = instances[index];
    let center = (frame.view * vec4f(splat.position, 1.0)).xyz;
    let clip = frame.projection * vec4f(center, 1.0);
    if splat.opacity <= 0.0 || clip.w <= 0.0 || clip.z < 0.0 {
        return out;
    }

    // Columns of M, where M * transpose(M) is the covariance in view space.
    let to_view = mat3x3f(frame.view[0].xyz, frame.view[1].xyz, frame.view[2].xyz);
    let m = mat3x3f(
        to_view * rotate(splat.rotation, vec3f(splat.scale.x, 0.0, 0.0)),
        to_view * rotate(splat.rotation, vec3f(0.0, splat.scale.y, 0.0)),
        to_view * rotate(splat.rotation, vec3f(0.0, 0.0, splat.scale.z)),
    );
    // Jacobian of the projection from view space to pixels, with Y up.
    let focal = vec2f(frame.projection[0][0], frame.projection[1][1]) * frame.viewport * 0.5;
    let depth = -center.z;
    let row_x = transpose(m) * vec3f(focal.x / depth, 0.0, focal.x * center.x / (depth * depth));
    let row_y = transpose(m) * vec3f(0.0, focal.y / depth, focal.y * center.y / (depth * depth));
    let xx = dot(row_x, row_x) + PIXEL_VARIANCE;
    let yy = dot(row_y, row_y) + PIXEL_VARIANCE;
    let xy = dot(row_x, row_y);

    // Principal axes of the 2D covariance.
    let middle = 0.5 * (xx + yy);
    let spread = length(vec2f(0.5 * (xx - yy), xy));
    let variances = vec2f(middle + spread, max(middle - spread, PIXEL_VARIANCE));
    var major = vec2f(1.0, 0.0);
    if spread > 1e-6 * middle {
        // Of two equivalent formulas, use the one that does not cancel.
        major = normalize(select(vec2f(xy, variances.x - xx), vec2f(variances.x - yy, xy), xx >= yy));
    }
    let radii = min(EXTENT * sqrt(2.0 * variances), vec2f(MAX_RADIUS));

    let ndc = clip.xy / clip.w;
    let margin = 1.0 + 2.0 * radii.x / frame.viewport;
    if any(abs(ndc) > margin) {
        return out;
    }

    let material = materials[index];
    var color = material.color;
    if frame.sh_degree > 0u {
        // Undo the motion since capture, so highlights turn with a deformed splat.
        let direction = normalize(splat.position - frame.eye);
        let conjugate = vec4f(-splat.rotation.xyz, splat.rotation.w);
        color += view_dependent_color(index, rotate(multiply(material.rotation, conjugate), direction));
    }

    let unit = vec2f(f32(corner & 1u), f32(corner >> 1u)) * 2.0 - 1.0;
    let pixels = unit.x * radii.x * major + unit.y * radii.y * vec2f(-major.y, major.x);
    out.position = vec4f(ndc + pixels * 2.0 / frame.viewport, clip.z / clip.w, 1.0);
    out.offset = unit * EXTENT;
    out.color = vec4f(clamp(color, vec3f(0.0), vec3f(1.0)), splat.opacity);
    return out;
}

@fragment
fn fragment(in: Varyings) -> @location(0) vec4f {
    let distance_squared = dot(in.offset, in.offset);
    if distance_squared > EXTENT * EXTENT {
        discard;
    }
    let alpha = in.color.a * exp(-distance_squared);
    return vec4f(in.color.rgb * alpha, alpha);
}
