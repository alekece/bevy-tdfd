struct LineStyle {
    color: vec4<f32>,
    width: f32,
    dashes: f32,
    crest: u32,
}

// Bevy's 3D material bind group.
@group(3) @binding(100) var<uniform> style: LineStyle;

// Two intersecting circles make a pointed leaf along the segment from base to tip.
fn leaf(point: vec2<f32>, base: vec2<f32>, tip: vec2<f32>, aa: f32) -> f32 {
    let mid = (base + tip) * 0.5;
    let half_axis = tip - mid;
    let offset = vec2(-half_axis.y, half_axis.x) * 0.8;
    let radius = length(half_axis - offset);
    let distance = max(length(point - mid - offset), length(point - mid + offset));
    return 1.0 - smoothstep(radius - aa, radius + aa, distance);
}

@fragment
fn fragment(@location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let point = uv * 2.0 - 1.0;
    let radius = length(point);
    let aa = max(fwidth(radius) * 0.5, 0.001);
    let edge = min(1.0 - radius, radius - (1.0 - style.width));
    var coverage = smoothstep(-aa, aa, edge);

    if style.dashes > 0.0 {
        let dash = cos(atan2(point.y, point.x) * style.dashes);
        coverage *= smoothstep(-0.2, 0.1, dash);
    }

    if style.crest != 0u {
        let base = vec2(0.0, 0.984);
        let left = leaf(point, base, vec2(-0.083, 0.864), aa);
        let right = leaf(point, base, vec2(0.060, 0.900), aa);
        coverage = max(coverage, max(left, right));
    }

    return vec4(style.color.rgb, style.color.a * coverage);
}
