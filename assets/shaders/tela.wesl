import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// The picture of the city over the window. Smaller than it, it is stretched
// with a Catmull-Rom curve, in five looks at the picture instead of sixteen,
// and its edges are sharpened within what is around them, so that no halo
// appears.

// Width and height of the picture in pixels; how much to sharpen.
@group(1) @binding(0) var<uniform> numbers: vec4<f32>;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var picture_sampler: sampler;

fn look(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(picture, picture_sampler, at / numbers.xy, 0.0).rgb;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let at = in.uv * numbers.xy;
    if numbers.z <= 0.0 {
        return vec4(look(at), 1.0);
    }
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = middle - 1.0;
    let p12 = middle + w2 / w12;
    let p3 = middle + 2.0;
    let north = look(vec2(p12.x, p0.y));
    let west = look(vec2(p0.x, p12.y));
    let here = look(p12);
    let east = look(vec2(p3.x, p12.y));
    let south = look(vec2(p12.x, p3.y));
    let weights = array(w12.x * w0.y, w0.x * w12.y, w12.x * w12.y, w3.x * w12.y, w12.x * w3.y);
    let all = weights[0] + weights[1] + weights[2] + weights[3] + weights[4];
    var colour = (north * weights[0] + west * weights[1] + here * weights[2]
        + east * weights[3] + south * weights[4]) / all;
    let near = (look(at + vec2(1.0, 0.0)) + look(at - vec2(1.0, 0.0))
        + look(at + vec2(0.0, 1.0)) + look(at - vec2(0.0, 1.0))) * 0.25;
    colour += (colour - near) * numbers.z;
    let low = min(here, min(min(north, south), min(east, west)));
    let high = max(here, max(max(north, south), max(east, west)));
    return vec4(clamp(colour, low, high), 1.0);
}
