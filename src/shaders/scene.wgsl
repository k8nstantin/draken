// Draws the quads of one layer. The numbers of the paints are those of `Paint` in src/frame.rs. What a pixel costs
// decides the speed of a frame, so there is one short function for each kind of quad, and a corner carries little.

struct Layer {
    window: vec2f,
    at: vec2f,
    cell: vec2f,
    scale: f32,
    background: f32,
    letters: f32,
    presence: f32,
    cursor_floor: f32,
    melt: f32,
    // The sine and the cosine of the tilt, how deep the cylinder is, and how far the eye is: 0 without a tilt.
    tilt: vec4f,
    middle: vec2f,
}

@group(0) @binding(0) var<uniform> layer: Layer;
@group(1) @binding(0) var plain: texture_2d<f32>;
@group(1) @binding(1) var coloured: texture_2d<f32>;
@group(1) @binding(2) var smooth_edges: sampler;
@group(2) @binding(0) var halos: texture_2d<f32>;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) piece: vec2f,
    @location(1) @interpolate(flat) ink: vec4f,
    // 1 for what shines, and 0 for a ground.
    @location(2) @interpolate(flat) shines: f32,
}

// What is seen, and the light of it from which the glow is made. A ground covers the light of what lies below it, and
// has none itself. Without a glow only the first one is painted.
struct Two {
    @location(0) seen: vec4f,
    @location(1) light: vec4f,
}

fn both(seen: vec4f, shines: f32) -> Two {
    return Two(seen, vec4f(seen.rgb * shines, seen.a));
}

const PAPER = 0u;
const LETTER = 1u;
const PICTURE = 2u;
const SHADE = 3u;
const SOLID = 4u;
const CURSOR = 5u;
const RAIN = 8u;
const BACKGROUND = 9u;
const HALO = 10u;
// The same as `DULL` in src/frame.rs.
const DULL = 256u;

fn scatter(first: u32, second: u32) -> f32 {
    var mixed = (first * 0x9e3779b1u) ^ (second * 0x85ebca77u);
    mixed = (mixed ^ (mixed >> 15u)) * 0x2c1b3c6du;
    mixed = (mixed ^ (mixed >> 12u)) * 0x297a2d39u;
    return f32((mixed ^ (mixed >> 15u)) >> 8u) / 16777216.0;
}

// How solid a paint is, before the dissolve.
fn level(paint: u32) -> f32 {
    switch paint {
        case LETTER, PICTURE, SOLID: { return layer.letters; }
        case SHADE: { return layer.letters * (1.0 - layer.background); }
        case CURSOR: { return max(layer.letters, layer.cursor_floor * layer.presence); }
        case BACKGROUND: { return layer.background * (1.0 - layer.melt); }
        case HALO: { return 1.0; }
        default: { return layer.presence; }
    }
}

@vertex
fn corner(
    @builtin(vertex_index) index: u32,
    @location(0) place: vec4f,
    @location(1) piece: vec4<u32>,
    @location(2) ink: vec4f,
    @location(3) number: u32,
) -> Corner {
    let paint = number % DULL;
    let side = vec2f(f32(index & 1u), f32(index >> 1u));
    let bounds = vec4f(piece);
    // The picture of a halo is larger than its letter, by the same on every side.
    let reach = select(vec2f(0.0), 0.5 * (bounds.zw - place.zw), paint == HALO);
    let size = place.zw + 2.0 * reach;
    var spot = place.xy - reach + side * size;
    var solid = level(paint);
    var light = 0.0;
    var fall = 0.0;
    if (layer.melt > 0.0 && paint != BACKGROUND && paint != SHADE) {
        // Each cell lets go at its own moment: it lights up, falls and is gone.
        let cell = vec2<u32>(max(floor(place.xy / layer.cell), vec2f(0.0)));
        let past = layer.melt * 1.4 - scatter(cell.x + 7u, cell.y + 3u);
        fall = clamp(past / 0.4, 0.0, 1.0);
        spot.y += fall * fall * layer.cell.y * (3.0 + 9.0 * scatter(cell.x, 11u));
        solid *= 1.0 - fall;
        light = select(0.0, 0.5 * (1.0 - fall), past > 0.0);
    }
    let window = layer.at + spot * layer.scale;
    // Pixel for pixel a letter is taken as it is. Between the pixels, half a pixel less keeps its neighbour on the
    // sheet out of it.
    let exact = layer.scale == 1.0 && fall == 0.0 && layer.tilt.y == 1.0 && all(size == bounds.zw);
    let inset = select(0.5, 0.0, exact);
    let across = vec2f(select(side.x, 1.0 - side.x, paint == RAIN), side.y);
    let sheet = select(textureDimensions(plain), textureDimensions(coloured), paint == PICTURE);
    let full = ink.a * solid;
    var seen = window;
    var far = 1.0;
    if (layer.tilt.w > 0.0) {
        // The same as `Tilt::seen` in src/frame.rs. The chip divides by `far`, and so fills in perspective.
        let flat = window - layer.middle;
        let near = layer.tilt.z * (layer.tilt.y - 1.0) - flat.y * layer.tilt.x;
        far = (layer.tilt.w - near) / layer.tilt.w;
        seen = layer.middle + vec2f(flat.x, flat.y * layer.tilt.y + layer.tilt.z * layer.tilt.x) / far;
    }
    var out: Corner;
    out.position = vec4f(seen.x / layer.window.x * 2.0 - 1.0, 1.0 - seen.y / layer.window.y * 2.0, 0.0, 1.0) * vec4f(far, far, 1.0, far);
    out.piece = (bounds.xy + inset + across * (bounds.zw - 2.0 * inset)) / vec2f(sheet);
    out.ink = vec4f(mix(ink.rgb, vec3f(1.0), light) * full, full);
    out.shines = select(1.0, 0.0, number >= DULL || paint == PAPER || paint == BACKGROUND);
    return out;
}

@fragment
fn plain_ink(in: Corner) -> Two {
    return both(in.ink, in.shines);
}

@fragment
fn letter(in: Corner) -> Two {
    return both(in.ink * textureSampleLevel(plain, smooth_edges, in.piece, 0.0).r, in.shines);
}

@fragment
fn picture(in: Corner) -> Two {
    let seen = textureSampleLevel(coloured, smooth_edges, in.piece, 0.0);
    return both(vec4f(seen.rgb * seen.a, seen.a) * in.ink.a, in.shines);
}

// One halo, into the picture of all of them, which holds nothing but how dark it is.
@fragment
fn halo(in: Corner) -> @location(0) vec4f {
    return vec4f(in.ink.a * textureSampleLevel(plain, smooth_edges, in.piece, 0.0).r);
}

// All halos at once.
@fragment
fn shade(in: Corner) -> Two {
    let dark = textureSampleLevel(halos, smooth_edges, in.position.xy / layer.window, 0.0).r;
    return both(vec4f(0.0, 0.0, 0.0, dark * in.ink.a), 0.0);
}
