// Bevy's 3D material group, binding 100: linear RGB and dash count.
@group(3) @binding(100) var<uniform> color_and_dashes: vec4<f32>;

@fragment
fn fragment(@location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {
    // The plane spans the territory's diameter; its inscribed circle is the leash.
    let point = uv * 2.0 - 1.0;
    let radius = length(point);
    let aa = max(fwidth(radius), 0.001);
    let edge = min(1.0 - radius, radius - 0.94);
    var coverage = smoothstep(0.0, aa, edge);

    if color_and_dashes.w > 0.0 {
        // A periodic mask keeps the dashes continuous across the angle seam.
        let dash = cos(atan2(point.y, point.x) * color_and_dashes.w);
        coverage *= smoothstep(-0.25, 0.05, dash);
    }

    return vec4<f32>(color_and_dashes.rgb, coverage);
}
