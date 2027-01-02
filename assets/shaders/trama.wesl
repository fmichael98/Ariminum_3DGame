import bevy_pbr::render::{
    mesh_bindings::mesh,
    mesh_view_bindings::view,
    pbr_bindings,
    pbr_functions,
};

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    render::pbr_prepass_functions,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@if(!PREPASS_PIPELINE && SCREEN_SPACE_AMBIENT_OCCLUSION)
import bevy_pbr::{
    render::mesh_view_bindings::screen_space_ambient_occlusion_texture,
    render::pbr_lighting::perceptualRoughnessToRoughness,
    ssao::utils::ssao_multibounce,
};

// The surfaces of the city, without their pictures being seen to come back.
//
// Every point takes its piece of picture from a place that only depends on
// where it is: the city is always the same. How, says the rule of the map for
// each surface (crates/map/data/ripetizioni.json). Where the place jumps from a
// point to the next the pictures are read with the slopes of the coordinates
// as they were, or blurred lines would appear along the cuts; everywhere else
// in the usual way, which costs less and is crisper on what is seen askew.
//
// What is counted (courses, tiles) is counted on the coordinates of the
// picture; what is only strewn (tones, dirt, patches) is strewn in metres
// around, in the space of who carries it: a bench that is pushed away keeps
// its own.

struct Rule {
    // How far the tone strays; how much dirt there is; how many metres the
    // picture covers.
    tone: vec4<f32>,
    // The colour of the dirt, and 1 if it runs down.
    dirt: vec4<f32>,
    // Free: how many patches in a repetition. Courses: how many, where the
    // first begins, how long a stretch is, how long it fades. Tiles: how far
    // each strays in tone. Cubes: how much of their shade is seen.
    way: vec4<f32>,
    // Courses: how many are alike, how many joints each has. What is true of
    // the surface, a bit each. 1 to do with less.
    list: vec4<u32>,
    numbers: array<vec4<f32>, 64>,
}

const UNEVEN = 1u;
const ONE = 2u;
const FIXED = 4u;
const SHUFFLED = 8u;
const UPRIGHT = 16u;
const TURNS = 32u;
const RELIEF = 64u;
const CUBES = 128u;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> rule: Rule;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var colours: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var pictures: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var relief: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var matter: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var cubes: texture_2d<f32>;

fn has(bit: u32) -> bool {
    return (rule.list.z & bit) != 0u;
}

fn number(at: u32) -> f32 {
    return rule.numbers[at >> 2u][at & 3u];
}

// A number from 0 to 1, always the same for the same place.
fn chance(at: vec2<f32>) -> f32 {
    var p = fract(at.xyx * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

fn chances(x: vec4<f32>, y: vec4<f32>, z: f32) -> vec4<f32> {
    var a = fract(x * 0.1031);
    var b = fract(y * 0.1031);
    var c = vec4(fract(z * 0.1031));
    let d = a * (c + 31.32) + b * (b + 31.32) + c * (a + 31.32);
    a += d;
    b += d;
    c += d;
    return fract((a + b) * c);
}

// Patches about as large as one, in every direction: 0 to 1, half in the middle.
fn spots(at: vec3<f32>) -> f32 {
    let i = floor(at);
    var f = at - i;
    f = f * f * (3.0 - 2.0 * f);
    let x = vec4(i.x, i.x + 1.0, i.x, i.x + 1.0);
    let y = vec4(i.y, i.y, i.y + 1.0, i.y + 1.0);
    let corners = mix(chances(x, y, i.z), chances(x, y, i.z + 1.0), f.z);
    let sides = mix(corners.xy, corners.zw, f.y);
    return (mix(sides.x, sides.y, f.x) - 0.5) * 1.16 + 0.5;
}

// Where a point is for who carries it. The city does not move: for it this is
// the place in the world.
fn place_of(world: vec3<f32>, instance: u32) -> vec3<f32> {
    let frame = mesh[instance].world_from_local;
    let away = world - vec3(frame[0].w, frame[1].w, frame[2].w);
    return frame[0].xyz * away.x + frame[1].xyz * away.y + frame[2].xyz * away.z;
}

// From where a point takes its piece of picture: one place or, while one
// fades into the other, two.
struct Look {
    here: vec2<f32>,
    there: vec2<f32>,
    // How much of the second is seen.
    part: f32,
    // By how much each is turned: cosine and sine of a quarter of a turn.
    turned: vec4<f32>,
    // The tone of its own piece: a tile.
    own: f32,
}

@if(!WEAVE_FREE && !WEAVE_COURSES && !WEAVE_TILES)
fn choose(uv: vec2<f32>, place: vec3<f32>) -> Look {
    return Look(uv, uv, 0.0, vec4(1.0, 0.0, 1.0, 0.0), 1.0);
}

@if(WEAVE_FREE)
fn quarter(layer: f32) -> vec2<f32> {
    let q = floor(chance(vec2(layer, 23.0)) * 4.0);
    return select(vec2(1.0 - q, 0.0), vec2(0.0, 2.0 - q), (u32(q) & 1u) == 1u);
}

// Wide patches divide the surface in layers, each with the picture moved
// somewhere else. The even ones are read here, the odd ones there: each
// changes place only while the other is seen.
@if(WEAVE_FREE)
fn choose(uv: vec2<f32>, place: vec3<f32>) -> Look {
    let at = spots(place * rule.way.x / rule.tone.z + 17.3) * 16.0;
    let layer = floor(at);
    let even = 2.0 * floor(layer * 0.5 + 0.5);
    let odd = 2.0 * floor(layer * 0.5) + 1.0;
    var look: Look;
    look.turned = vec4(1.0, 0.0, 1.0, 0.0);
    if has(TURNS) {
        look.turned = vec4(quarter(even), quarter(odd));
    }
    look.here = turn(uv, look.turned.xy) + vec2(chance(vec2(even, 3.0)), chance(vec2(even, 9.0)));
    look.there = turn(uv, look.turned.zw) + vec2(chance(vec2(odd, 3.0)), chance(vec2(odd, 9.0)));
    // Where one does with less, fewer points are read twice.
    let half_way = select(0.2, 0.07, rule.list.w == 1u);
    look.part = smoothstep(0.5 - half_way, 0.5 + half_way, at - layer);
    if even > layer {
        look.part = 1.0 - look.part;
    }
    look.own = 1.0;
    return look;
}

fn turn(at: vec2<f32>, by: vec2<f32>) -> vec2<f32> {
    return vec2(by.x * at.x - by.y * at.y, by.y * at.x + by.x * at.y);
}

// Where a stretch of a course takes its stones: `row` is its course in the
// whole city, `course` in the picture.
@if(WEAVE_COURSES)
fn taken(at: vec2<f32>, row: f32, course: u32, rest: f32, stretch: f32, begins: f32) -> vec2<f32> {
    let a = chance(vec2(row * 1.37 + 5.0, stretch));
    let b = chance(vec2(stretch + 31.0, row));
    let count = u32(rule.way.x);
    var source = course;
    var y = at.y;
    var joints = 0u;
    if has(UNEVEN) {
        joints = 2u * count;
        if has(SHUFFLED) {
            let alike = rule.list.x;
            source = u32(number(2u * count + course * alike + u32(b * f32(alike) * 0.9999)));
            joints += count * alike;
        }
        // Stretched by the little by which the two differ.
        let more = number(count + source) / number(count + course);
        y = number(source) + (rest - number(course)) * more;
    } else if has(SHUFFLED) {
        let down = u32(b * rule.way.x * 0.9999);
        source = (course + down) % count;
        y += f32(down) / rule.way.x;
    }
    var x = at.x + a;
    let each = rule.list.y;
    if each > 0u {
        x = number(joints + source * each + u32(a * f32(each) * 0.9999)) + at.x - begins;
    }
    return select(vec2(x, y), vec2(y, x), has(UPRIGHT));
}

// Every course slides on its own and changes every metre or two. The joints
// along it go on; the cut falls in a joint across it, or fades in a finger.
@if(WEAVE_COURSES)
fn choose(uv: vec2<f32>, place: vec3<f32>) -> Look {
    let at = select(uv, uv.yx, has(UPRIGHT));
    let count = rule.way.x;
    var rest = 0.0;
    var course = 0u;
    var row = 0.0;
    if has(UNEVEN) {
        let whole = floor(at.y - number(0u));
        rest = at.y - whole;
        for (var i = 1u; i < u32(count); i++) {
            course = select(course, i, rest >= number(i));
        }
        row = whole * count + f32(course);
    } else if !has(ONE) {
        row = floor((at.y - rule.way.y) * count);
        course = u32(row - count * floor(row / count)) % u32(count);
    }
    let every = rule.way.z;
    var begins = chance(vec2(row, 71.0)) * every;
    if has(FIXED) {
        // All the stones are as long: the cuts stay on their grid.
        begins = number(course * rule.list.y);
    }
    let along = (at.x - begins) / every;
    let stretch = floor(along);
    var look: Look;
    look.here = taken(at, row, course, rest, stretch, begins + stretch * every);
    look.there = look.here;
    look.turned = vec4(1.0, 0.0, 1.0, 0.0);
    look.own = 1.0;
    if rule.way.w > 0.0 {
        look.part = saturate((along - stretch - 1.0) * every / rule.way.w + 1.0);
        if look.part > 0.0 {
            look.there = taken(at, row, course, rest, stretch + 1.0, 0.0);
        }
    }
    return look;
}

@if(WEAVE_TILES)
const ACROSS = 11u;
@if(WEAVE_TILES)
const DOWN = 6u;

// A joint is never straight: each tile is laid a finger higher or lower.
@if(WEAVE_TILES)
fn joint(column: f32, line: f32) -> f32 {
    return line + 0.1 * (chance(vec2(column, line)) - 0.5);
}

// Each tile of the roof is one of those of the picture, taken whole with its
// edges.
@if(WEAVE_TILES)
fn choose(uv: vec2<f32>, place: vec3<f32>) -> Look {
    let x = (uv.x - number(0u)) * f32(ACROSS);
    let y = (uv.y - number(ACROSS + 1u)) * f32(DOWN);
    let column = floor(x);
    var line = floor(y + 0.5);
    line -= select(0.0, 1.0, y < joint(column, line));
    let above = joint(column, line);
    let below = joint(column, line + 1.0);
    let which = u32(chance(vec2(line * 1.37 + 5.0, column)) * f32(ACROSS * DOWN) * 0.9999);
    let c = which % ACROSS;
    let first = ACROSS + 1u + which;
    var look: Look;
    look.here = vec2(
        mix(number(c), number(c + 1u), x - column),
        mix(number(first), number(first + ACROSS), (y - above) / (below - above)),
    );
    look.there = look.here;
    look.turned = vec4(1.0, 0.0, 1.0, 0.0);
    // From where a tile is smaller than a point they are all as the middle one.
    let small = max(length(dpdx(uv)), length(dpdy(uv))) * f32(ACROSS);
    let strays = 2.0 * rule.way.x * (1.0 - smoothstep(0.35, 1.0, small));
    look.own = 1.0 + strays * (chance(vec2(column, line * 1.7)) - 0.5);
    return look;
}

// How the coordinates change from a point to the next, before any jump; and
// whether there is a jump here.
struct Slopes {
    x: vec2<f32>,
    y: vec2<f32>,
    jumps: bool,
}

fn slopes_of(uv: vec2<f32>, look: Look) -> Slopes {
    let bias = exp2(view.mip_bias);
    var slopes = Slopes(dpdx(uv) * bias, dpdy(uv) * bias, false);
    @if(WEAVE_COURSES || WEAVE_TILES) {
        let moved = look.here - uv;
        let leap = abs(dpdx(moved)) + abs(dpdy(moved));
        let usual = 0.001 + 0.25 * max(length(slopes.x), length(slopes.y));
        var seen = step(usual, max(leap.x, leap.y));
        // The card works on squares of four points: if one sees the jump, the
        // other three must know it.
        seen += fwidth(seen);
        seen += fwidth(seen);
        slopes.jumps = seen > 0.0;
    }
    return slopes;
}

// How many metres of ground there are in a point of the screen.
fn ground_of(slopes: Slopes) -> f32 {
    return rule.tone.z * max(length(slopes.x), length(slopes.y));
}

fn look_here(picture: texture_2d<f32>, look: Look, slopes: Slopes) -> vec4<f32> {
    if slopes.jumps {
        return textureSampleGrad(picture, pictures, look.here, slopes.x, slopes.y);
    }
    return textureSampleBias(picture, pictures, look.here, view.mip_bias);
}

// The second place is another one at every cut, but where a copy fades into
// the next: there it changes only while it is not seen.
fn look_there(picture: texture_2d<f32>, look: Look, slopes: Slopes) -> vec4<f32> {
    @if(WEAVE_FREE)
    return textureSampleBias(picture, pictures, look.there, view.mip_bias);
    @else
    return textureSampleGrad(picture, pictures, look.there, slopes.x, slopes.y);
}

fn look_up(picture: texture_2d<f32>, look: Look, slopes: Slopes) -> vec4<f32> {
    var seen = vec4(0.0);
    if look.part < 1.0 {
        seen = look_here(picture, look, slopes);
    }
    if look.part > 0.0 {
        let other = look_there(picture, look, slopes);
        seen = select(other, mix(seen, other, look.part), look.part < 1.0);
    }
    return seen;
}

// A relief that has been turned leans the wrong way: it is turned back.
fn lean(seen: vec3<f32>, by: vec2<f32>) -> vec3<f32> {
    let n = seen * 2.0 - 1.0;
    return vec3(n.x * by.x - n.y * by.y, n.x * by.y + n.y * by.x, n.z);
}

fn look_up_relief(look: Look, slopes: Slopes) -> vec3<f32> {
    var seen = vec3(0.0);
    if look.part < 1.0 {
        seen = lean(look_here(relief, look, slopes).xyz, look.turned.xy);
    }
    if look.part > 0.0 {
        let other = lean(look_there(relief, look, slopes).xyz, look.turned.zw);
        seen = select(other, mix(seen, other, look.part), look.part < 1.0);
    }
    return seen * 0.5 + 0.5;
}

@if(VERTEX_TANGENTS)
fn normal_of(in: VertexOutput, look: Look, slopes: Slopes) -> vec3<f32> {
    if !has(RELIEF) {
        return normalize(in.world_normal);
    }
    let frame = pbr_functions::calculate_tbn_mikktspace(in.world_normal, in.world_tangent);
    var seen = look_up_relief(look, slopes);
    // The joints of the cubes seen askew would be stripes: the relief goes out
    // before they do.
    @if(WEAVE_CUBES) {
        let n = seen * 2.0 - 1.0;
        let left = 1.0 - smoothstep(0.015, 0.06, ground_of(slopes));
        seen = normalize(vec3(n.xy * left, n.z)) * 0.5 + 0.5;
    }
    return pbr_functions::apply_normal_mapping(
        pbr_bindings::material.flags, frame, false, true, seen);
}

// How much is left of patches so many to a metre, when a point of the screen
// is this wide: what is smaller than a point would only flicker.
fn left(many: f32, wide: f32) -> f32 {
    return 1.0 - smoothstep(0.25, 0.6, many * wide);
}

// A slow change of tone, and what the years have left.
fn strewn(place: vec3<f32>) -> vec3<f32> {
    let less = rule.list.w == 1u;
    let p = place / rule.tone.z;
    var tone = 1.0 + 2.0 * rule.tone.x
        * (0.62 * spots(p * 0.29 + 3.1) + 0.38 * spots(p * 0.97 - 8.7) - 0.5);
    if rule.tone.y <= 0.0 {
        return vec3(tone);
    }
    let wide = max(length(dpdx(place)), length(dpdy(place)));
    // Halos, spots, and from near by what is in the pores. From afar each is
    // what it is in the middle, so that a wall is as dark as from near by.
    var third = 0.5;
    if !less && left(4.9, wide) > 0.0 {
        third = mix(0.5, spots(place * 4.9 + 7.9), left(4.9, wide));
    }
    let halo = 0.5 * spots(place * 0.55 + 41.7) + 0.3 * spots(place * 1.7 - 12.3) + 0.2 * third;
    var spot = 0.5;
    var spotted = 0.278;
    if left(2.3, wide) > 0.0 {
        var small = 0.5;
        if left(7.3, wide) > 0.0 {
            small = mix(0.5, spots(place * 7.3 - 31.0), left(7.3, wide));
        }
        spot = 0.55 * spots(place * 2.3 + 5.5) + 0.45 * small;
        spotted = mix(0.278, smoothstep(0.46, 0.74, spot), left(2.3, wide));
    }
    var pores = 0.265;
    if !less && left(15.0, wide) > 0.0 {
        let fine = 0.55 * spots(place * 15.0 + 2.2) + 0.45 * spots(place * 37.0 - 6.6);
        pores = mix(0.265, smoothstep(0.44, 0.78, fine), left(15.0, wide));
    }
    var dirt = 0.42 * smoothstep(0.34, 0.72, halo) + 0.5 * spotted + 0.55 * pores * (0.35 + spot);
    if rule.dirt.w > 0.0 {
        // Water draws it down: narrow and long streaks, in groups.
        var streaks = 0.208;
        if !less && left(9.0, wide) > 0.0 {
            let run = 0.6 * spots(place * vec3(9.0, 0.55, 9.0) + 3.3)
                + 0.4 * spots(place * vec3(1.3, 0.35, 1.3) - 9.1);
            streaks = mix(0.208, smoothstep(0.5, 0.78, run), left(9.0, wide));
        }
        dirt = 0.9 * dirt + 0.34 * streaks;
    }
    // Where rain has washed it is a little lighter than it was.
    return tone * mix(vec3(1.07), rule.dirt.rgb, rule.tone.y * min(dirt, 1.15));
}

// The porphyry in arcs, as the map tells it (`docs/PACCHETTO.md`, «Il porfido
// ad archi»): the arcs stay, and each cube of the city has a shade of its own,
// that only depends on where it is. `wide`: how many metres of ground there
// are in a point of the screen. A cube smaller than a point would glitter.
@if(WEAVE_CUBES)
fn shade(uv: vec2<f32>, place: vec3<f32>, wide: f32) -> vec3<f32> {
    var tint = vec3(1.0);
    let seen = rule.way.x * (1.0 - smoothstep(0.03, 0.09, wide));
    if has(CUBES) && seen > 0.0 {
        // Numbers, not colours: red and green say which cube of the picture,
        // blue in which picture of those around its middle is.
        let size = vec2<f32>(textureDimensions(cubes));
        let at = vec2<i32>(min(fract(uv) * size, size - 1.0));
        let told = floor(textureLoad(cubes, at, 0).rgb * 255.0 + 0.5);
        let home = floor(told.b / 28.0 + 0.5);
        let tile = floor(uv) + vec2(home - 3.0 * floor(home / 3.0), floor(home / 3.0)) - 1.0;
        let own = vec2(tile.x * 61.0 + told.r * 7.0, tile.y * 89.0 + told.g);
        let light = 1.014 + 0.34 * (chance(own) - 0.5);
        let kind = chance(own + vec2(33.0, 0.0));
        let warm = 0.05 * (chance(own + vec2(77.0, 0.0)) - 0.5);
        tint = vec3(1.0 + warm, 1.0, 1.0 - warm);
        if kind < 0.045 {
            tint = vec3(0.74, 0.74, 0.76);
        } else if kind < 0.145 {
            tint = vec3(1.1, 0.96, 0.87);
        }
        tint = mix(vec3(1.0), light * tint, seen);
    }
    // Wide patches with crooked edges: 28, 11 and 3 metres. The rule strews
    // them on the coordinates of the picture; here on the place, which is the
    // same but where the paving turns: there they go on.
    let p = place / rule.tone.z;
    let q = p + 0.7 * vec3(spots(p * 0.31 + 5.3), 0.0, spots(p * 0.31 + 41.9));
    let patches = 0.5 * spots(q * 0.23 + 3.1) + 0.3 * spots(q * 0.61 - 8.7)
        + 0.2 * spots(q * 1.9 + 1.7) - 0.5;
    return tint * (1.0 + patches * vec3(0.36, 0.34, 0.3));
}

// Ours, and only for packages older than that rule. Their picture is not
// planed: the sides of an arc, where the joints are thicker, are darker than
// the middle, and from afar a street is all stripes. The colour of each
// column is brought to that of the whole as one goes away.
@if(WEAVE_CUBES)
fn levelled(seen: vec4<f32>, picture: texture_2d<f32>, uv: vec2<f32>, wide: f32) -> vec4<f32> {
    let away = smoothstep(0.012, 0.04, wide);
    if away <= 0.0 {
        return seen;
    }
    let last = f32(textureNumLevels(picture)) - 1.0;
    let all = textureSampleLevel(picture, pictures, vec2(0.5), last);
    // Thirty-two points for a side: each column is the mean of its height.
    var column = vec4(0.0);
    for (var i = 0u; i < 8u; i++) {
        column += 0.125 * textureSampleLevel(
            picture, pictures, vec2(uv.x, 0.0625 + 0.125 * f32(i)), max(last - 5.0, 0.0));
    }
    let even = seen * mix(vec4(1.0), all / max(column, vec4(0.01)), away);
    return mix(even, all, smoothstep(0.04, 0.12, wide));
}

@if(!PREPASS_PIPELINE)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    @if(VISIBILITY_RANGE_DITHER)
    pbr_functions::visibility_range_dither(in.position, in.visibility_range_dither);

    // The pictures are ours, and the engine does not see them: it says all
    // the rest.
    var surface = pbr_input_from_standard_material(in, is_front);
    let place = place_of(in.world_position.xyz, in.instance_index);
    let look = choose(in.uv, place);
    let slopes = slopes_of(in.uv, look);

    var picture = look_up(colours, look, slopes);
    // Red: occlusion; green: roughness.
    var grain = look_up(matter, look, slopes);
    @if(WEAVE_CUBES)
    let tint = shade(in.uv, place, ground_of(slopes));
    @else
    let tint = strewn(place) * look.own;
    @if(WEAVE_CUBES)
    if !has(CUBES) {
        let wide = min(length(dpdx(place)), length(dpdy(place)));
        picture = levelled(picture, colours, in.uv, wide);
        grain = levelled(grain, matter, in.uv, wide);
    }
    let colour = surface.material.base_color.rgb * picture.rgb * tint;
    surface.material.base_color = vec4(colour, 1.0);
    surface.material.perceptual_roughness *= grain.g;
    surface.diffuse_occlusion = vec3(grain.r);
    @if(SCREEN_SPACE_AMBIENT_OCCLUSION) {
        // As the engine does, with the colour and the roughness of the pictures.
        let pixel = vec2<i32>(in.position.xy - view.viewport.xy);
        let open = textureLoad(screen_space_ambient_occlusion_texture, pixel, 0i).r;
        surface.diffuse_occlusion = min(surface.diffuse_occlusion, ssao_multibounce(open, colour));
        let facing = max(dot(surface.N, surface.V), 0.0001);
        let rough = perceptualRoughnessToRoughness(surface.material.perceptual_roughness);
        surface.specular_occlusion = saturate(pow(facing + open, exp2(-16.0 * rough - 1.0)) - 1.0 + open);
    }
    @if(!LOAD_PREPASS_NORMALS && VERTEX_TANGENTS)
    surface.N = normal_of(in, look, slopes);

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(surface);
    out.color = main_pass_post_lighting_processing(surface, out.color);
    return out;
}

@if(PREPASS_PIPELINE && PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    @if(VISIBILITY_RANGE_DITHER)
    pbr_functions::visibility_range_dither(in.position, in.visibility_range_dither);

    var out: FragmentOutput;
    @if(UNCLIPPED_DEPTH_ORTHO_EMULATION)
    out.frag_depth = in.unclipped_depth;
    @if(NORMAL_PREPASS && !VERTEX_TANGENTS)
    out.normal = vec4(normalize(in.world_normal) * 0.5 + 0.5, 1.0);
    @if(NORMAL_PREPASS && VERTEX_TANGENTS) {
        let look = choose(in.uv, place_of(in.world_position.xyz, in.instance_index));
        out.normal = vec4(normal_of(in, look, slopes_of(in.uv, look)) * 0.5 + 0.5, 1.0);
    }
    @if(MOTION_VECTOR_PREPASS)
    out.motion_vector = pbr_prepass_functions::calculate_motion_vector(in.world_position, in.previous_world_position);
    return out;
}

@if(PREPASS_PIPELINE && !PREPASS_FRAGMENT)
@fragment
fn fragment(in: VertexOutput) {
}
