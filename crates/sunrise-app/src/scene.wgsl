struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    sun_view_proj: mat4x4<f32>,
    // The same for what stands still, from world coordinates.
    field_sun_view_proj: mat4x4<f32>,
    // xyz camera position relative to the scene origin, w = light passing one layer of film.
    eye: vec4<f32>,
    // xyz towards the sun, w = brightness from 0 to 1.
    sun: vec4<f32>,
    // xy wind in m/s, z = time in s, w = shadow map texel size in m.
    wind: vec4<f32>,
    // Scene origin in the world, wrapped so the grass pattern stays precise.
    origin: vec4<f32>,
    // xy middle of the tarp relative to the scene origin, zw from there to the middle of a side.
    tarp: vec4<f32>,
    // x = height of the scene origin, y = 1 with a soccer field and 0 without, z = texel size in m of
    // the shadow map for what stands still.
    field: vec4<f32>,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;
@group(1) @binding(2) var field_shadow_map: texture_depth_2d;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn sky_color(dir: vec3<f32>) -> vec3<f32> {
    let up = max(dir.z, 0.0);
    let zenith = vec3(0.10, 0.27, 0.62);
    let horizon = vec3(0.56, 0.72, 0.90);
    var c = mix(horizon, zenith, pow(up, 0.45));
    // Overcast when there is little sunlight.
    let gray = vec3(0.55, 0.59, 0.64) * (0.85 + 0.25 * up);
    c = mix(gray, c, smoothstep(0.05, 0.75, g.sun.w));
    let s = max(dot(dir, g.sun.xyz), 0.0);
    c += g.sun.w * (vec3(1.0, 0.85, 0.6) * pow(s, 24.0) * 0.18 + vec3(1.0, 0.95, 0.85) * smoothstep(0.9994, 0.9998, s) * 4.0);
    return c;
}

// Scene coordinates to world coordinates.
fn in_world(p: vec3<f32>) -> vec3<f32> {
    return p + vec3(g.origin.xy, g.field.x);
}

// How much sunlight gets past the trees and poles.
fn past_field(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let p = g.field_sun_view_proj * vec4(in_world(world) + normal * (g.field.z * 2.0), 1.0);
    let uv = p.xy * vec2(0.5, -0.5) + 0.5;
    let texel = 1.0 / vec2<f32>(textureDimensions(field_shadow_map));
    var sum = 0.0;
    for (var i = 0; i < 4; i++) {
        let off = vec2(f32(i & 1), f32(i >> 1)) - 0.5;
        sum += textureSampleCompareLevel(field_shadow_map, shadow_sampler, uv + off * texel * 1.5, p.z - 0.0008);
    }
    let inside = g.field.y > 0.5 && all(uv > vec2(0.0)) && all(uv < vec2(1.0)) && p.z < 1.0;
    return select(1.0, 0.12 + 0.88 * sum / 4.0, inside);
}

fn sunlit(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    return past_field(world, normal) * past_shapes(world, normal);
}

fn past_shapes(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let p = g.sun_view_proj * vec4(world + normal * (g.wind.w * 2.0), 1.0);
    let uv = p.xy * vec2(0.5, -0.5) + 0.5;
    var sum = 0.0;
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2(f32(x), f32(y)) * texel, p.z - 0.0008);
        }
    }
    let inside = all(uv > vec2(0.0)) && all(uv < vec2(1.0)) && p.z < 1.0;
    return select(1.0, sum / 9.0, inside);
}

// Light that still reaches the ground in a shadow. Meant for the balloon's: light passes its film
// twice. Slightly too bright for the solid things.
fn in_shade(s: f32) -> f32 {
    return mix(0.6 * g.eye.w * g.eye.w, 1.0, s);
}

fn on_tarp(p: vec2<f32>) -> bool {
    let off = p - g.tarp.xy;
    let half = g.tarp.zw;
    let square = dot(half, half);
    return abs(dot(off, half)) < square && abs(dot(off, vec2(-half.y, half.x))) < square;
}

fn tone(c: vec3<f32>) -> vec4<f32> {
    // Filmic curve (Narkowicz ACES fit), then gamma: the target stores display values.
    let x = c * 0.85;
    let m = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3(0.0), vec3(1.0));
    return vec4(pow(m, vec3(1.0 / 2.2)), 1.0);
}

fn haze(c: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let v = world - g.eye.xyz;
    let d = length(v);
    // Far grass fades into the line of trees at the edge of the field.
    let brightness = 0.45 + 0.55 * g.sun.w;
    return mix(c, vec3(0.20, 0.31, 0.19) * brightness, 1.0 - exp(-d / 330.0));
}

fn lit(albedo: vec3<f32>, normal: vec3<f32>, world: vec3<f32>, shade: f32) -> vec3<f32> {
    let direct = vec3(1.0, 0.94, 0.82) * 2.3 * g.sun.w * max(dot(normal, g.sun.xyz), 0.0) * shade;
    let sky = mix(vec3(0.20, 0.24, 0.14), vec3(0.50, 0.60, 0.74), 0.5 + 0.5 * normal.z);
    return albedo * (direct + sky * (0.55 + 0.35 * g.sun.w));
}

// ---- Sky ----

struct SkyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
    let p = vec2(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    return SkyOut(vec4(p, 1.0, 1.0), p);
}

@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
    let far = g.inv_view_proj * vec4(in.ndc, 1.0, 1.0);
    let dir = normalize(far.xyz / far.w - g.eye.xyz);
    var c = sky_color(dir);
    // A line of distant trees and hills, by compass direction.
    let a = atan2(dir.y, dir.x);
    let ring = vec2(cos(a), sin(a));
    let hills = 0.022 + 0.030 * noise(ring * 3.0 + 7.0);
    let trees = 0.010 + 0.012 * noise(ring * 26.0) + 0.006 * noise(ring * 110.0);
    let edge = fwidth(dir.z) + 0.0005;
    c = mix(c, vec3(0.34, 0.47, 0.56) * (0.45 + 0.55 * g.sun.w), (1.0 - smoothstep(hills - edge, hills + edge, dir.z)) * 0.75);
    c = mix(c, vec3(0.15, 0.25, 0.15) * (0.45 + 0.55 * g.sun.w), (1.0 - smoothstep(trees - edge, trees + edge, dir.z)) * 0.85);
    return tone(c);
}

// ---- Ground ----

struct GroundOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

@vertex
fn vs_ground(@builtin(vertex_index) i: u32) -> GroundOut {
    var corners = array<vec2<f32>, 6>(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0),
                                      vec2(-1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0));
    let p = vec3(corners[i] * 3000.0 + g.eye.xy, g.origin.w);
    return GroundOut(g.view_proj * vec4(p, 1.0), p);
}

// Distance to the edge of a rectangle around the origin.
fn to_edge(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let q = abs(p) - half;
    return abs(length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0));
}

// How much white paint there is, from 0 to 1. `blur` is the size of a pixel in metres. A common size of
// field, and the sizes inside it that the rules of soccer give.
fn paint(p: vec2<f32>, blur: f32) -> f32 {
    let end = vec2(abs(p.x) - 50.0, p.y);
    var d = to_edge(p, vec2(50.0, 32.0));
    if abs(p.y) < 32.0 {
        d = min(d, abs(p.x));
    }
    d = min(d, abs(length(p) - 9.15));
    if end.x < 0.0 {
        d = min(d, to_edge(end, vec2(16.5, 20.15)));
        d = min(d, to_edge(end, vec2(5.5, 9.16)));
        if end.x < -16.5 {
            d = min(d, abs(length(end + vec2(11.0, 0.0)) - 9.15));
        }
    }
    let half = 0.06;
    // Thinner than a pixel, a line gets fainter instead of breaking up.
    let share = min(1.0, 2.0 * half / max(blur, 0.001));
    let wide = max(half, 0.5 * blur);
    return g.field.y * share * (1.0 - smoothstep(wide - 0.5 * blur, wide + 0.5 * blur + 0.01, d));
}

fn grass_color(p: vec2<f32>, blur: f32) -> vec3<f32> {
    let patches = noise(p * 0.13) * 0.6 + noise(p * 0.55 + 11.0) * 0.4;
    let grass = mix(vec3(0.070, 0.130, 0.032), vec3(0.165, 0.205, 0.070), patches);
    return mix(grass, vec3(0.62, 0.64, 0.58), 0.85 * paint(p, blur));
}

@fragment
fn fs_ground(in: GroundOut) -> @location(0) vec4<f32> {
    let p = in.world.xy + g.origin.xy;
    let d = distance(in.world, g.eye.xyz);
    var c = grass_color(p, length(fwidth(p)) * 0.7);
    let fine = noise(p * 23.0) * 0.5 + noise(p * 71.0) * 0.5;
    c *= mix(0.55 + 0.9 * fine, 1.0, smoothstep(6.0, 45.0, d));
    c = lit(c, vec3(0.0, 0.0, 1.0), in.world, in_shade(sunlit(in.world, vec3(0.0, 0.0, 1.0))));
    return tone(haze(c, in.world));
}

// ---- Grass blades ----

struct BladeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) @interpolate(flat) root: vec3<f32>,
};

// Blades fill a square around the point the camera looks at, wrapping as it moves.
@vertex
fn vs_blade(@builtin(vertex_index) v: u32, @builtin(instance_index) n: u32) -> BladeOut {
    let extent = 26.0;
    let seed = vec2(f32(n % 1024u), f32(n / 1024u));
    let place = vec2(hash(seed + 0.17), hash(seed + 71.3)) * extent;
    let local = fract((place - g.origin.xy) / extent) * extent - 0.5 * extent;
    let p = local + g.origin.xy;
    let r = hash(seed + 5.5);
    let angle = r * 6.2831853;
    let fade = 1.0 - smoothstep(0.36 * extent, 0.5 * extent, length(local));
    let height = (0.045 + 0.075 * hash(seed + 9.1)) * select(fade, 0.0, on_tarp(local));
    let across = vec3(cos(angle), sin(angle), 0.0) * 0.0065;

    let t = f32(v / 2u) * 0.5;
    let sidestep = select(-1.0, 1.0, (v & 1u) == 1u) * (1.0 - t);
    let speed = length(g.wind.xy);
    let gust = 0.6 + 0.4 * sin(g.wind.z * (2.0 + 0.5 * speed) + dot(p, vec2(0.9, 0.6)) + r * 3.0);
    let lean = g.wind.xy * 0.10 * gust + vec2(cos(angle + 1.6), sin(angle + 1.6)) * 0.45 * (r - 0.3);
    let bend = lean / (1.0 + length(lean));
    let root = vec3(local, g.origin.w);
    let world = root + across * sidestep + height * vec3(bend * t * t, t);
    let color = grass_color(p, 0.02) * (0.55 + 1.1 * t) * (0.75 + 0.5 * hash(seed + 2.2));
    return BladeOut(g.view_proj * vec4(world, 1.0), world, color, root);
}

@fragment
fn fs_blade(in: BladeOut) -> @location(0) vec4<f32> {
    let c = lit(in.color, vec3(0.0, 0.0, 1.0), in.world, in_shade(sunlit(in.root + vec3(0.0, 0.0, 0.05), vec3(0.0, 0.0, 1.0))));
    return tone(haze(c, in.world));
}

// ---- Everything that moves ----

struct SolidOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // rgb, and a = how glossy.
    @location(2) color: vec4<f32>,
};

@vertex
fn vs_solid(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec4<f32>) -> SolidOut {
    return SolidOut(g.view_proj * vec4(position, 1.0), position, normal, color);
}

@vertex
fn vs_shadow(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return g.sun_view_proj * vec4(position, 1.0);
}

// The side of a thin sheet that faces the camera.
fn facing(in: SolidOut) -> vec3<f32> {
    let n = normalize(in.normal);
    return select(-n, n, dot(n, g.eye.xyz - in.world) >= 0.0);
}

@fragment
fn fs_solid(in: SolidOut) -> @location(0) vec4<f32> {
    if in.color.a < -2.5 {
        return vec4(pow(in.color.rgb, vec3(1.0 / 2.2)), 1.0);
    }
    return surface(in, in_shade(sunlit(in.world, facing(in))), 0.0);
}

// ---- What stands still ----

@vertex
fn vs_scenery(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec4<f32>) -> SolidOut {
    var p = position - vec3(g.origin.xy, g.field.x);
    if color.a < -1.5 {
        p += normal * 0.0005 * distance(p, g.eye.xyz); // a wire, at least about a pixel wide
    }
    return SolidOut(g.view_proj * vec4(p, 1.0), p, normal, color);
}

@vertex
fn vs_field_shadow(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return g.field_sun_view_proj * vec4(position, 1.0);
}

@fragment
fn fs_scenery(sheet: SolidOut) -> @location(0) vec4<f32> {
    let away = g.eye.xyz - sheet.world;
    if dot(away, away) < 9.0 {
        discard; // do not block the view
    }
    var in = sheet;
    let leaves = sheet.color.a < -0.5 && sheet.color.a > -1.5;
    in.color.a = max(in.color.a, 0.0);
    if !leaves {
        return surface(in, in_shade(sunlit(in.world, facing(in))), 0.0);
    }
    let p = in_world(in.world);
    let clumps = noise(p.xy * 2.3 + p.z * 1.7) * 0.5 + noise(p.yz * 2.9 - p.x * 1.3) * 0.5;
    let fine = noise(p.xz * 9.0 + p.y * 7.0) * 0.5 + noise(p.yx * 11.0 + p.z * 8.0) * 0.5;
    let n = normalize(in.normal);
    // Gaps between the leaves at the edges.
    if dot(n, normalize(away)) < 0.42 * (fine - 0.35) {
        discard;
    }
    in.normal = normalize(n + 0.9 * vec3(clumps - 0.5, fine - 0.5, 0.5 * (clumps + fine) - 0.35));
    // Less light reaches the leaves low down and further in.
    in.color = vec4(in.color.rgb * (0.45 + 0.5 * clumps + 0.5 * fine) * (0.8 + 0.35 * n.z), 0.0);
    return surface(in, mix(0.35, 1.0, past_field(in.world, n)), 0.12);
}

const FILM_COLOR = vec3<f32>(0.095, 0.10, 0.112);

@fragment
fn fs_film(sheet: SolidOut) -> @location(0) vec4<f32> {
    // Folds in slack film, see `fold` in shapes.rs. Tilts the normal by the slope of a height, as in
    // Mikkelsen, "Bump Mapping Unparametrized Surfaces on the GPU" (2010).
    let across = 3.14159265 * sheet.color.x;
    let height = sheet.color.y * (0.5 * cos(across) + 0.12 * cos(3.0 * across));
    let dx = dpdx(sheet.world);
    let dy = dpdy(sheet.world);
    let n0 = normalize(sheet.normal);
    let rx = cross(dy, n0);
    let ry = cross(n0, dx);
    let det = dot(dx, rx);
    let slope = sign(det) * (dpdx(height) * rx + dpdy(height) * ry);
    var in = sheet;
    // Seen exactly edge-on, there is no slope to work out.
    let tilted = abs(det) * n0 - slope;
    in.normal = n0;
    if dot(tilted, tilted) > 1e-30 {
        in.normal = normalize(tilted);
    }
    in.color = vec4(FILM_COLOR, sheet.color.a);
    let n = facing(in);
    let view = normalize(g.eye.xyz - in.world);
    let passes = g.eye.w;
    // Light from the far side makes thin film glow a little.
    let through = passes * max(-dot(n, g.sun.xyz), 0.0);
    let c = surface(in, max(sunlit(in.world, n), passes), through);
    // Seen at a slant, there is more film to look through.
    let clear = pow(passes, 1.0 / max(dot(n, view), 0.15));
    return vec4(c.rgb, 1.0 - clear);
}

fn surface(in: SolidOut, shade: f32, through: f32) -> vec4<f32> {
    let view = normalize(g.eye.xyz - in.world);
    let n = facing(in);
    var c = lit(in.color.rgb, n, in.world, shade);
    c += in.color.rgb * vec3(1.0, 0.94, 0.82) * 2.3 * g.sun.w * through;
    let gloss = in.color.a;
    let fresnel = 0.04 + 0.96 * pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 5.0);
    let mirror = reflect(-view, n);
    let ground = vec3(0.12, 0.17, 0.06) * (0.5 + g.sun.w);
    let around = mix(ground, sky_color(mirror), smoothstep(-0.15, 0.15, mirror.z));
    c += gloss * fresnel * around;
    let half_way = normalize(view + g.sun.xyz);
    let spark = pow(max(dot(n, half_way), 0.0), 90.0) * 2.2 + pow(max(dot(n, half_way), 0.0), 14.0) * 0.16;
    c += gloss * spark * g.sun.w * shade * vec3(1.0, 0.95, 0.85);
    return tone(haze(c, in.world));
}

// ---- Copy to the window ----

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;

struct CopyOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_copy(@builtin(vertex_index) i: u32) -> CopyOut {
    let p = vec2(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    return CopyOut(vec4(p, 0.0, 1.0), p * vec2(0.5, -0.5) + 0.5);
}

@fragment
fn fs_copy(in: CopyOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(picture, picture_sampler, in.uv, 0.0);
}
