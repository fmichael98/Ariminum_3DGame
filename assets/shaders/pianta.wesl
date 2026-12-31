import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// The map in the corner: the chart of the city turned so that up is ahead,
// with who is there.

struct Paper {
    // The middle, east and north; metres from the middle to the top; where
    // up is (radians, 0 = north, towards west).
    view: vec4<f32>,
    // North-west corner of the chart, and its size, in metres.
    sheet: vec4<f32>,
    // How round it is (1: a circle), how wide one sees (radians, 0: not
    // shown), width over height, half its height in pixels.
    shape: vec4<f32>,
    // East and north of somebody from the middle, how much they are seen,
    // and who they are: 0 nobody, 1 a mate, 2 a foe.
    people: array<vec4<f32>, 12>,
    // 1 by day: as printed on paper; 0 by night: as on a screen.
    hour: vec4<f32>,
}

@group(1) @binding(0) var<uniform> paper: Paper;
@group(1) @binding(1) var chart: texture_2d<f32>;
@group(1) @binding(2) var chart_sampler: sampler;

const STREET = vec3(0.0065, 0.0085, 0.013);
const ROAD = vec3(0.020, 0.025, 0.036);
const HOUSE = vec3(0.062, 0.076, 0.108);
const EDGE = vec3(0.27, 0.33, 0.44);
const GREEN = vec3(0.014, 0.048, 0.022);
const WATER = vec3(0.010, 0.055, 0.125);
// By day a dark map in the corner of a sunny picture is a hole.
const DAY_STREET = vec3(0.66, 0.64, 0.58);
const DAY_ROAD = vec3(0.93, 0.92, 0.88);
const DAY_HOUSE = vec3(0.42, 0.375, 0.32);
const DAY_EDGE = vec3(0.16, 0.135, 0.11);
const DAY_GREEN = vec3(0.36, 0.55, 0.24);
const DAY_WATER = vec3(0.27, 0.52, 0.72);
const INK = vec3(0.035, 0.04, 0.055);
const CHALK = vec3(0.94, 0.94, 0.90);
const AMBER = vec3(1.0, 0.47, 0.055);
const MATE = vec3(0.03, 0.72, 0.80);
const FOE = vec3(1.0, 0.09, 0.03);

fn turned(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec2(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn rounded(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + radius;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let aspect = paper.shape.z;
    // Up is up, 1 is the top.
    let p = vec2((in.uv.x * 2.0 - 1.0) * aspect, 1.0 - in.uv.y * 2.0);
    let pixel = 1.0 / paper.shape.w;
    let reach = paper.view.z;
    let place = turned(p, paper.view.w) * reach + paper.view.xy;
    let uv = vec2(place.x - paper.sheet.x, paper.sheet.y - place.y) / paper.sheet.zw;
    let seen = textureSampleLevel(chart, chart_sampler, uv, 0.0);
    let inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);

    let day = paper.hour.x;
    var colour = mix(STREET, DAY_STREET, day);
    colour = mix(colour, mix(ROAD, DAY_ROAD, day), seen.g * inside);
    colour = mix(colour, mix(GREEN, DAY_GREEN, day), seen.b * inside);
    colour = mix(colour, mix(WATER, DAY_WATER, day), seen.a * inside);
    // Crisp whatever the scale: as wide as a pixel of the screen.
    let soft = clamp(reach * pixel * 0.55, 0.08, 0.5);
    let house = smoothstep(0.5 - soft, 0.5 + soft, seen.r) * inside;
    let border = house * (1.0 - smoothstep(0.62, 0.98, seen.r));
    colour = mix(colour, mix(HOUSE, DAY_HOUSE, day), house);
    colour = mix(colour, mix(EDGE, DAY_EDGE, day), border * 0.55);

    // What is in front of the eyes.
    let far = length(p);
    if paper.shape.y > 0.0 {
        let aside = abs(atan2(p.x, p.y));
        let cone = (1.0 - smoothstep(paper.shape.y * 0.5 - 0.03, paper.shape.y * 0.5 + 0.03, aside))
            * (1.0 - smoothstep(0.1, 0.85, far));
        colour = mix(colour + CHALK * cone * 0.07, mix(colour, AMBER, cone * 0.34), day);
    }

    for (var i = 0; i < 12; i++) {
        let who = paper.people[i];
        if who.w == 0.0 {
            continue;
        }
        var at = turned(who.xy, -paper.view.w) / reach;
        let edge = vec2(aspect, 1.0) - 9.0 * pixel;
        // One's own stay on the border when they are farther.
        if who.w == 1.0 {
            if paper.shape.x > 0.99 {
                at = at * min(1.0, edge.y / max(length(at), 1e-4));
            } else {
                at = clamp(at, -edge, edge);
            }
        }
        let away = length(p - at) / pixel;
        let mark = select(FOE, MATE, who.w == 1.0);
        colour = mix(colour, vec3(0.0), (1.0 - smoothstep(6.0, 7.5, away)) * 0.8 * who.z);
        colour = mix(colour, mark, (1.0 - smoothstep(4.4, 5.6, away)) * who.z);
    }

    // The player: an arrow, always looking up.
    let q = vec2(abs(p.x), p.y) / pixel;
    let arrow = max(dot(q - vec2(0.0, 10.0), normalize(vec2(17.0, 7.0))), dot(q - vec2(0.0, -3.5), normalize(vec2(-0.55, -1.0))));
    colour = mix(colour, vec3(0.0), (1.0 - smoothstep(1.0, 2.4, arrow)) * 0.85);
    colour = mix(colour, AMBER, 1.0 - smoothstep(-0.7, 0.7, arrow));

    let edge = rounded(p, vec2(aspect, 1.0), paper.shape.x) / pixel;
    let rim = smoothstep(-2.6, -1.4, edge);
    colour = mix(colour, mix(CHALK, INK, day), rim * mix(0.55, 0.8, day));
    let alpha = mix(0.93, 0.97, max(house, rim)) * (1.0 - smoothstep(-1.0, 0.0, edge));
    return vec4(colour, alpha);
}
