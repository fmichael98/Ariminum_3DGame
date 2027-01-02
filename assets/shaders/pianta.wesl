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
    // Who plays: east and north from the middle, where they look (as `view`
    // tells it), and how far their eyes are drawn (0: they are not there).
    me: vec4<f32>,
    // Where they go: east and north from the middle, and 1 if they do.
    goal: vec4<f32>,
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
const GOAL = vec3(0.86, 0.08, 0.62);

fn turned(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let s = sin(angle);
    let c = cos(angle);
    return vec2(c * p.x - s * p.y, s * p.x + c * p.y);
}

fn rounded(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + radius;
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// How much of what covers this pixel. From high up a pixel is many squares of
// the chart, and one of them alone would flicker.
fn covered(uv: vec2<f32>, squares: f32, along: vec2<f32>) -> vec4<f32> {
    let many = i32(clamp(ceil(squares * 0.5), 1.0, 6.0));
    if many == 1 {
        return textureSampleLevel(chart, chart_sampler, uv, 0.0);
    }
    var sum = vec4(0.0);
    for (var y = 0; y < many; y++) {
        for (var x = 0; x < many; x++) {
            let off = (vec2(f32(x), f32(y)) + 0.5) / f32(many) - 0.5;
            sum += textureSampleLevel(chart, chart_sampler, uv + off * along, 0.0);
        }
    }
    return sum / f32(many * many);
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
    let metres = reach * pixel;
    let squares = metres * f32(textureDimensions(chart).x) / paper.sheet.z;
    let seen = covered(uv, squares, metres / paper.sheet.zw);
    let inside = step(0.0, uv.x) * step(uv.x, 1.0) * step(0.0, uv.y) * step(uv.y, 1.0);

    let day = paper.hour.x;
    var colour = mix(STREET, DAY_STREET, day);
    // A street narrower than a pixel is still a street.
    let road = clamp(seen.g * clamp(metres * 0.7, 1.0, 3.0), 0.0, 1.0);
    colour = mix(colour, mix(ROAD, DAY_ROAD, day), road * inside);
    colour = mix(colour, mix(GREEN, DAY_GREEN, day), seen.b * inside);
    colour = mix(colour, mix(WATER, DAY_WATER, day), seen.a * inside);
    // Crisp whatever the scale: as wide as a pixel of the screen.
    let soft = clamp(reach * pixel * 0.55, 0.08, 0.5);
    let house = smoothstep(0.5 - soft, 0.5 + soft, seen.r) * inside;
    let border = house * (1.0 - smoothstep(0.62, 0.98, seen.r)) * (1.0 - smoothstep(1.2, 3.0, metres));
    colour = mix(colour, mix(HOUSE, DAY_HOUSE, day), house);
    colour = mix(colour, mix(EDGE, DAY_EDGE, day), border * 0.55);

    // What is in front of the eyes.
    let eyes = p - turned(paper.me.xy, -paper.view.w) / reach;
    let ahead = turned(eyes, paper.view.w - paper.me.z);
    if paper.shape.y > 0.0 && paper.me.w > 0.0 {
        let far = length(ahead) / paper.me.w;
        let aside = abs(atan2(ahead.x, ahead.y));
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

    // Where one goes: a diamond, on the border when it is farther.
    if paper.goal.z > 0.0 {
        var at = turned(paper.goal.xy, -paper.view.w) / reach;
        at = at * min(1.0, (1.0 - 13.0 * pixel) / max(length(at), 1e-4));
        let gap = abs(p - at) / pixel;
        let away = gap.x + gap.y;
        colour = mix(colour, CHALK, 1.0 - smoothstep(12.0, 13.5, away));
        colour = mix(colour, GOAL, 1.0 - smoothstep(8.6, 10.0, away));
    }

    // The player: an arrow that points where they look.
    if paper.me.w > 0.0 {
        let larger = select(1.0, 1.7, paper.me.w < 1.0);
        let q = vec2(abs(ahead.x), ahead.y) / pixel / larger;
        let arrow = max(dot(q - vec2(0.0, 10.0), normalize(vec2(17.0, 7.0))), dot(q - vec2(0.0, -3.5), normalize(vec2(-0.55, -1.0))));
        colour = mix(colour, vec3(0.0), (1.0 - smoothstep(1.0, 2.4, arrow)) * 0.85);
        colour = mix(colour, AMBER, 1.0 - smoothstep(-0.7, 0.7, arrow));
    }

    let edge = rounded(p, vec2(aspect, 1.0), paper.shape.x) / pixel;
    let rim = smoothstep(-2.6, -1.4, edge);
    colour = mix(colour, mix(CHALK, INK, day), rim * mix(0.55, 0.8, day));
    let alpha = mix(0.93, 0.97, max(house, rim)) * (1.0 - smoothstep(-1.0, 0.0, edge));
    return vec4(colour, alpha);
}
