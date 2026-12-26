// What is done to the picture as a whole: the glow, and at last scanlines, dark edges, bent glass and the jolt.

struct Finish {
    window: vec2f,
    glow: f32,
    tube: f32,
    bulge: f32,
    glitch: f32,
    glitch_seed: f32,
    scale: f32,
    gaps: f32,
}

@group(0) @binding(0) var<uniform> finish: Finish;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var blurred: texture_2d<f32>;
@group(0) @binding(3) var smooth_edges: sampler;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn whole(@builtin(vertex_index) index: u32) -> Corner {
    let side = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Corner(vec4f(side.x * 2.0 - 1.0, 1.0 - side.y * 2.0, 0.0, 1.0), side);
}

// The bright parts of the picture, small.
@fragment
fn bright(in: Corner) -> @location(0) vec4f {
    let step = 1.0 / vec2f(textureDimensions(picture));
    var sum = vec4f(0.0);
    for (var y = -1.0; y <= 1.0; y += 2.0) {
        for (var x = -1.0; x <= 1.0; x += 2.0) {
            sum += textureSampleLevel(picture, smooth_edges, in.at + vec2f(x, y) * step, 0.0);
        }
    }
    let seen = sum * 0.25;
    let light = max(seen.r, max(seen.g, seen.b));
    return seen * smoothstep(0.05, 0.4, light);
}

fn blur(at: vec2f, way: vec2f) -> vec4f {
    let step = way / vec2f(textureDimensions(picture));
    var sum = textureSampleLevel(picture, smooth_edges, at, 0.0) * 0.19638;
    sum += (textureSampleLevel(picture, smooth_edges, at + step * 1.41176, 0.0)
        + textureSampleLevel(picture, smooth_edges, at - step * 1.41176, 0.0)) * 0.29675;
    sum += (textureSampleLevel(picture, smooth_edges, at + step * 3.29412, 0.0)
        + textureSampleLevel(picture, smooth_edges, at - step * 3.29412, 0.0)) * 0.09442;
    sum += (textureSampleLevel(picture, smooth_edges, at + step * 5.17647, 0.0)
        + textureSampleLevel(picture, smooth_edges, at - step * 5.17647, 0.0)) * 0.01064;
    return sum;
}

@fragment
fn blur_across(in: Corner) -> @location(0) vec4f {
    return blur(in.at, vec2f(1.0, 0.0));
}

@fragment
fn blur_down(in: Corner) -> @location(0) vec4f {
    return blur(in.at, vec2f(0.0, 1.0));
}

fn scatter(value: f32) -> f32 {
    return fract(sin(value * 127.1 + finish.glitch_seed * 311.7) * 43758.5453);
}

// The same as `seen_at` in src/curve.rs.
fn seen_at(point: vec2f) -> vec2f {
    let from_middle = point * 2.0 - 1.0;
    let bent = from_middle * (1.0 + finish.bulge * from_middle.yx * from_middle.yx);
    return bent * 0.5 + 0.5;
}

@fragment
fn last(in: Corner) -> @location(0) vec4f {
    var at = seen_at(in.at);
    if (any(at < vec2f(0.0)) || any(at > vec2f(1.0))) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    var split = 0.0;
    if (finish.glitch > 0.0) {
        let band = floor(at.y * 36.0);
        at.x += select(0.0, (scatter(band) - 0.5) * 0.08, scatter(band + 50.0) > 0.55) * finish.glitch;
        split = 0.004 * finish.glitch;
    }
    var seen = textureSampleLevel(picture, smooth_edges, at, 0.0);
    if (split > 0.0) {
        let red = textureSampleLevel(picture, smooth_edges, at + vec2f(split, 0.0), 0.0);
        let blue = textureSampleLevel(picture, smooth_edges, at - vec2f(split, 0.0), 0.0);
        seen = vec4f(red.r, seen.g, blue.b, max(seen.a, max(red.a, blue.a)));
    }
    // Between the places of a cluster nothing is, no light of theirs either.
    if (finish.gaps > 0.0 && seen.a <= 0.0) {
        return vec4f(0.0);
    }
    if (finish.glow > 0.0) {
        let light = textureSampleLevel(blurred, smooth_edges, at, 0.0).rgb * finish.glow;
        let rgb = min(seen.rgb + light, vec3f(1.0));
        seen = vec4f(rgb, max(seen.a, max(rgb.r, max(rgb.g, rgb.b))));
    }
    if (finish.tube > 0.0) {
        let line = 0.5 + 0.5 * cos(at.y * finish.window.y / finish.scale * 2.0943951);
        let from_middle = at * 2.0 - 1.0;
        let edge = smoothstep(0.7, 2.0, dot(from_middle, from_middle));
        let kept = (1.0 - 0.28 * line * finish.tube) * (1.0 - 0.5 * edge * finish.tube);
        let dark = edge * 0.6 * finish.tube;
        seen = vec4f(seen.rgb * kept, seen.a + (1.0 - seen.a) * dark);
    }
    return seen;
}
