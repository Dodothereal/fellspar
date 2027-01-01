struct VOut { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> };

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> VOut {
    let p = vec2<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    var o: VOut;
    // Depth zero is infinitely far with reversed depth.
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

// Three independent 10-bit samples. Integer cells keep both stars and impact
// sites fixed between frames, including on GPUs with different sin precision.
fn sky_hash(cell: vec3<i32>) -> vec3<f32> {
    let v = vec3<u32>(cell);
    var h = v.x * 0x9E3779B1u ^ v.y * 0x85EBCA77u ^ v.z * 0xC2B2AE3Du;
    h ^= h >> 15u;
    h *= 0x2C1B3C6Du;
    h ^= h >> 12u;
    h *= 0x297A2D39u;
    return vec3<f32>(vec3<u32>(h, h >> 10u, h >> 20u) & vec3<u32>(1023u)) * (1.0 / 1024.0);
}

fn sky_noise(p: vec2<f32>) -> vec2<f32> {
    return textureSampleLevel(noise_tex, noise_smp, p, 0.0).rg - 0.5;
}

// Intersect a sparse volume of points with the unit sphere. There are no
// seams at the poles, and reflections sample the same stars as the sky.
fn starlight(p: vec3<f32>, density: f32, size: f32, pixel: f32) -> vec3<f32> {
    let cell = floor(p);
    let h = sky_hash(vec3<i32>(cell));
    if h.x >= density { return vec3<f32>(0.0); }
    let center = vec3<f32>(fract(h.x * 37.0), h.yz) * 0.48 + 0.26;
    let v = p - cell - center;
    let d2 = dot(v, v);
    if d2 > 0.065 { return vec3<f32>(0.0); }
    let power = fract(h.z * 29.0);
    let radius = size * (0.48 + 0.52 * power);
    let area = sq(radius) + sq(pixel * 0.52);
    let core = max(0.0, 1.0 - d2 / min(0.065, area));
    let spark = sq(max(0.0, 1.0 - d2 * 16.0)) * sq(radius) / (0.046 + d2 * 7.5);
    let twinkle = 0.88 + 0.12 * sin(F.cam_frac.w * (1.0 + h.y * 2.0) + h.z * 40.0);
    let tint = mix(vec3<f32>(0.52, 0.70, 1.35), vec3<f32>(1.38, 0.92, 0.58), h.y);
    return tint * (sq(core) * sq(radius) / area + spark) * (0.25 + 2.8 * sq(power)) * twinkle;
}

fn stars(dir: vec3<f32>) -> vec3<f32> {
    let px = length(F.ry.xyz);
    // A broken dust lane between two banks of starlight.
    let p = dir.xz / (1.0 + dir.y);
    let wisp = sky_noise(p * 1.12);
    let dust = sky_noise(p * 5.2 + wisp * 0.24);
    let h = dot(dir, normalize(vec3<f32>(0.5, 0.35, -0.79))) + wisp.x * 0.26;
    let band = exp(-sq(h * 4.4));
    let lane = 1.0 - 0.92 * exp(-sq((h + dust.x * 0.18) * 23.0));
    let veil = max(0.0, 0.32 + wisp.y * 1.5 + dust.y * 0.86);
    let tint = mix(vec3<f32>(0.046, 0.088, 0.18), vec3<f32>(0.19, 0.067, 0.16), smoothstep(-0.15, 0.2, wisp.x));
    let faint = starlight(dir * 158.0, 0.06 + band * 0.14, 0.15, px * 158.0);
    let bright = starlight(dir * 51.0, 0.083, 0.125, px * 51.0);
    return tint * band * lane * sq(veil) + faint * (0.48 + band * 0.52) + bright;
}

// Impact relief in the local tangent plane. The normal points inwards on
// the bowl wall and outwards on the talus. The last two components store
// changes to rock brightness and elevation at the terminator.
fn impact(q: vec2<f32>, roughness: f32) -> vec4<f32> {
    let d2 = dot(q, q);
    if d2 > 1.69 { return vec4<f32>(0.0); }
    let d = sqrt(d2) * (1.0 + roughness * (1.0 - smoothstep(1.0, 1.69, d2)));
    let slope = max(0.0, 1.0 - sq((d - 0.76) * 3.8));
    let rim = max(0.0, 1.0 - sq((d - 0.98) * 8.0));
    let talus = max(0.0, 1.0 - sq((d - 1.09) * 5.2));
    let bowl = 1.0 - smoothstep(0.46, 0.94, d);
    let peak = max(0.0, 1.0 - d * 4.5);
    let normal = q * (2.9 * peak - 0.98 * slope + 0.45 * talus);
    return vec4<f32>(normal, 0.48 * rim - 0.39 * bowl + 0.65 * peak, 0.08 * rim - 0.16 * bowl);
}

// One site per cell, with room for its entire rim. Varying both the centre
// and radius lets different scales overlap without a neighbour search.
fn pits(p: vec2<f32>, seed: i32, roughness: f32) -> vec4<f32> {
    let h = sky_hash(vec3<i32>(vec2<i32>(floor(p)), seed));
    let r = 0.055 + 0.25 * sq(h.x);
    let q = fract(p) - 0.5 - (h.yz - 0.5) * (1.0 - 2.6 * r);
    return impact(q / r, roughness);
}

fn moon_surface(n: vec3<f32>, sun: vec3<f32>, view: f32, pixel: f32, copper: bool) -> vec3<f32> {
    // Stereographic coordinates preserve round craters on the sphere. The
    // tangent basis of this map also gives the sun direction along the rock.
    let p = n.xy / (1.0 + n.z);
    let light = dot(n, sun);
    let along = sun.xy - n.xy * (sun.z + light) / (1.0 + n.z);
    let seed = select(0.31, 0.77, copper);
    let rock = sky_noise(p * 0.49 + seed);
    let uv = p + rock * 0.118;
    let map = uv * 1.28 + seed;
    let ridge = sky_noise(map);
    let escarpment = (ridge.y - sky_noise(map + along * 0.007).y) * 2.4;
    let grit = sky_noise(uv * 5.1 + ridge * 0.18);
    // The projected surface gets very small near the limb. Fade the
    // finest grain and crater field before they start to shimmer.
    let fine = 1.0 - smoothstep(0.010, 0.045, pixel / max(view, 0.07));
    let chip = sky_noise(p * 15.7) * fine;
    let terrain = rock.x + 0.50 * ridge.y + 0.22 * grit.x + 0.10 * chip.y;

    // Large, recognisable basins, with a fan of ejecta around the youngest.
    let site = select(vec2<f32>(-0.21, 0.17), vec2<f32>(0.26, -0.19), copper);
    let q = (p - site) * select(6.6, 8.0, copper);
    let r = length(q);
    let chipped = 0.16 * grit.y + 0.068 * chip.x;
    let ejecta = sky_noise(q / max(0.25, r) * 1.25 + p * 0.33 + grit * 0.13).y;
    let rays = smoothstep(0.03, 0.29, ejecta + 0.32 * grit.x) * smoothstep(0.8, 1.14, r) / (1.0 + sq(r - 1.0));
    var relief = impact(q, chipped) * 1.18;
    relief += impact((p + site * 1.74) * 9.5, chipped) * 0.82;
    relief += pits(p * 3.7 + seed, 142, chipped) * (0.86 * smoothstep(0.66, 1.38, r));
    relief += pits(p * 9.4 - seed, 269, chipped) * (0.80 * smoothstep(0.10, 1.21, r));
    if fine > 0.0 {
        relief += pits(p * 23.2 + seed, 367, chipped) * (0.62 * fine);
    }

    var rock_color: vec3<f32>;
    var fissure = 0.0;
    if copper {
        // Oxide terraces split by a sinuous fault with a hot, broken core.
        let fault = p.y + p.x * 0.47 + rock.y * 0.51 + ridge.x * 0.19 + grit.y * 0.065;
        let walls = abs(fault);
        let band = smoothstep(-0.08, 0.11, terrain + 0.08 * sin(fault * 24.0));
        rock_color = mix(vec3<f32>(0.30, 0.048, 0.045), vec3<f32>(1.14, 0.42, 0.16), band);
        rock_color = mix(rock_color, vec3<f32>(1.48, 0.86, 0.43), smoothstep(0.13, 0.32, terrain));
        rock_color *= 0.36 + 0.64 * smoothstep(0.045, 0.14, walls);
        relief -= vec4<f32>(0.25, 0.46, 0.0, 0.0) * sign(fault) * max(0.0, 1.0 - sq((walls - 0.071) * 21.0));
        let split = min(walls, abs(fault + 0.11 * rock.x - 0.21 * ridge.y));
        fissure = (1.0 - smoothstep(0.0, 0.021, split)) * smoothstep(-0.14, 0.15, ridge.y + chip.y * 0.5);
        fissure *= 0.18 + F.fog.w * 0.82;
    } else {
        // Blue-green basalt seas, weathered silver uplands and frost along
        // old shorelines. Sediment softens the relief on the basin floor.
        let shelf = smoothstep(-0.117, 0.014, terrain);
        let sea = mix(vec3<f32>(0.042, 0.084, 0.19), vec3<f32>(0.14, 0.43, 0.52), smoothstep(-0.26, -0.10, terrain));
        let high = mix(vec3<f32>(0.37, 0.44, 0.61), vec3<f32>(0.93, 1.04, 1.21), smoothstep(0.01, 0.24, terrain));
        rock_color = mix(sea, high, shelf);
        relief *= 0.66 + 0.34 * shelf;
    }
    rock_color = mix(rock_color, vec3<f32>(1.35, 1.22, 1.02), rays * 0.57);
    rock_color *= max(0.18, 1.0 + relief.z + 0.52 * grit.x + 0.72 * chip.y);

    let slope = relief.xy + grit * 0.29 + chip * 0.24;
    let diffuse = max(0.0, light + escarpment + dot(slope, along)) * inverseSqrt(1.0 + dot(slope, slope));
    let visible = smoothstep(-0.055, 0.074, light + relief.w + grit.y * 0.13);
    let direct = visible * diffuse * (0.28 + 0.97 / (0.38 + diffuse + view * 0.43));
    let bounce = vec3<f32>(0.019, 0.034, 0.077) * (0.40 + 0.60 * view);
    let rim = sq(sq(1.0 - view)) * (0.034 + 0.56 * visible);
    let haze = select(vec3<f32>(0.39, 0.72, 1.0), vec3<f32>(1.0, 0.47, 0.21), copper);
    return rock_color * (bounce + direct) + haze * rim + vec3<f32>(1.9, 0.34, 0.039) * fissure;
}

// Composite the whole disc, including its unlit side, over more distant
// light. Only rays through the sphere evaluate any geology.
fn moon(dir: vec3<f32>, m: vec4<f32>, copper: bool, behind: vec3<f32>) -> vec3<f32> {
    let c = dot(dir, m.xyz);
    if c < 1.0 - 4.0 * sq(m.w) { return behind; }
    let r2 = max(0.0, 1.0 - c * c) / sq(m.w);
    let edge = length(F.ry.xyz) / m.w;
    let phase = -dot(F.sun_dir.xyz, m.xyz);
    let limb = dot(dir - m.xyz * c, F.sun_dir.xyz) / m.w;
    let tint = select(vec3<f32>(0.28, 0.51, 1.0), vec3<f32>(1.0, 0.32, 0.14), copper);
    let halo = tint * (0.25 + 0.75 * smoothstep(-0.38, 0.74, phase + limb)) * (1.0 - smoothstep(4.0, 7.0, r2));
    let transmission = mix(0.44, 1.0, F.fog.w);
    let outer = behind + halo * (0.082 * transmission / (1.0 + max(0.0, r2 - 1.0) * 4.5));
    if r2 >= 1.0 + edge { return outer; }

    // Ray/sphere intersection, with the orbit normal as the spin axis.
    // The two poles follow the orbital tilts in render/sky.rs.
    let pole = select(vec3<f32>(0.0, 0.3335, 0.9428), vec3<f32>(0.0, 0.5810, -0.8139), copper);
    let east = normalize(cross(m.xyz, pole));
    let north = cross(east, m.xyz);
    let z = sqrt(max(0.0, 1.0 - r2));
    let normal = (dir * (c - m.w * z) - m.xyz) / m.w;
    let n = vec3<f32>(dot(normal, east), dot(normal, north), -dot(normal, m.xyz));
    let sun = vec3<f32>(dot(F.sun_dir.xyz, east), dot(F.sun_dir.xyz, north), phase);
    let body = moon_surface(n, sun, z, edge, copper);
    return mix(outer, body * transmission, 1.0 - smoothstep(1.0 - edge, 1.0 + edge, r2));
}

// A curtain of light in Skyreach. Project the folds by azimuth so the
// fine shafts follow the vertical even on a steep climb.
fn aurora(dir: vec3<f32>) -> vec3<f32> {
    if dir.y < 0.05 || dir.y > 0.86 { return vec3<f32>(0.0); }
    let t = F.cam_frac.w * 0.008;
    let az = normalize(dir.xz);
    let folds = sky_noise(az * 0.42 + vec2<f32>(t, -t * 0.42));
    let shafts = sky_noise(az * 3.9 + vec2<f32>(t, folds.x * 0.72 + dir.y * 0.18));
    let h = dir.y - 0.35 - folds.x * 0.53 - shafts.y * 0.042;
    let band = exp(-sq(h * 23.0)) + 0.56 * exp(-sq((h - 0.056) * 8.3));
    let tint = mix(vec3<f32>(0.06, 1.0, 0.67), vec3<f32>(0.46, 0.21, 1.0), smoothstep(0.01, 0.16, h));
    let fade = smoothstep(0.05, 0.24, dir.y) * (1.0 - smoothstep(0.64, 0.86, dir.y));
    return tint * band * fade * sq(max(0.0, 0.35 + folds.y * 0.51 + shafts.x * 0.69));
}

fn sky_full(ray: vec3<f32>, detail: bool, eye: vec3<f32>) -> vec3<HALF> {
    let dir = normalize(ray);
    var c = atmosphere(dir);
    let night = HALF(F.fog.w);
    let above = HALF(smoothstep(-0.02, 0.06, dir.y));
    let cinder = F.frame_index.z == 1u;
    let skyreach = F.frame_index.z == 2u;
    // Looking down between islands reveals a rolling cloud sea. Sample it
    // in world space so it moves past the player during flight.
    if skyreach && dir.y < -0.01 {
        let depth = max(80.0, world_y(eye) + 155.0);
        let under = world_xz(eye) + dir.xz * depth / max(-dir.y, 0.02);
        let swell = textureSampleLevel(noise_tex, noise_smp, under * 0.00052 + F.cam_frac.w * 0.0009, 0.0).r;
        let billow = textureSampleLevel(noise_tex, noise_smp, under * 0.002 - F.cam_frac.w * 0.0012, 0.0).g;
        let layer = HALF(smoothstep(0.31, 0.77, swell * 0.74 + billow * 0.26));
        let below = mix(vec3<HALF>(F.zenith.rgb) * HALF(0.65), vec3<HALF>(F.horizon.rgb) * HALF(1.26), layer);
        c = mix(c, below, HALF(smoothstep(0.01, 0.45, -dir.y)));
    }
    if detail && above > HALF(0.0) {
        var space = vec3<f32>(0.0);
        if F.fog.w > 0.01 { space = stars(dir) * F.fog.w; }
        let s = dot(dir, F.sun_dir.xyz);
        if cinder {
            let ring = HALF(smoothstep(0.991, 0.996, s) - smoothstep(0.997, 0.998, s));
            c = mix(c + vec3<HALF>(space) * above, vec3<HALF>(HALF(0.045), HALF(0.008), HALF(0.02)), HALF(smoothstep(0.996, 0.998, s)) * above);
            c += vec3<HALF>(HALF(2.8), HALF(0.75), HALF(0.14)) * ring * above;
        } else {
            let disc = smoothstep(0.99955, 0.99975, s);
            space += F.glow.rgb * disc * 22.0;
            space = moon(dir, F.moon_a, false, space);
            space = moon(dir, F.moon_b, true, space);
            c += vec3<HALF>(space) * above;
            if skyreach && F.fog.w > 0.01 { c += vec3<HALF>(aurora(dir)) * night; }
        }
    }
    // Two cloud decks on a gently curved ceiling.
    if F.weather.y > 0.0 && dir.y > 0.012 {
        let base = 420.0 - world_y(eye);
        if base > 20.0 {
            let t = base / (dir.y + 0.035 * (1.0 - dir.y));
            let p = world_xz(eye) + dir.xz * t;
            let d = HALF(cloud_density(p));
            if d > HALF(0.0) {
                let toward = mix(normalize(F.sun_dir.xz), normalize(F.moon_a.xz), select(F.fog.w, 0.0, cinder)) * 95.0;
                let lit = HALF(1.0 - cloud_density(p + toward) * 0.75);
                let rim = HALF(sq(sq(sq(max(dot(dir, F.sun_dir.xyz), 0.0)))));
                let day = vec3<HALF>(F.light_color.rgb) * HALF(0.30 * F.sun_dir.w);
                let billow = HALF(sky_noise(p * 0.0031 + F.cam_frac.w * 0.002).x);
                let diffuse = HALF(0.9) + HALF(0.16) * lit - HALF(0.24) * d + HALF(0.53) * billow;
                var cc = (vec3<HALF>(F.ambient_up.rgb) * HALF(0.62) + vec3<HALF>(F.horizon.rgb) * HALF(0.22)) * diffuse;
                cc += day * (HALF(0.25) + HALF(0.94) * lit + billow * HALF(0.48)) + vec3<HALF>(F.glow.rgb) * rim * lit * HALF(0.55);
                if !cinder && night > HALF(0.0) {
                    let ice = HALF(max(0.0, dot(dir, F.moon_a.xyz) * 6.0 - 5.0));
                    let rust = HALF(max(0.0, dot(dir, F.moon_b.xyz) * 9.0 - 8.0));
                    let cold = ice * ice * HALF(0.54 - 0.46 * dot(F.sun_dir.xyz, F.moon_a.xyz));
                    let warm = rust * rust * HALF(0.54 - 0.46 * dot(F.sun_dir.xyz, F.moon_b.xyz));
                    let scatter = vec3<HALF>(HALF(0.16), HALF(0.26), HALF(0.53)) * cold + vec3<HALF>(HALF(0.37), HALF(0.096), HALF(0.056)) * warm;
                    cc += scatter * night * lit * (HALF(1.0) - HALF(0.76) * d);
                }
                cc *= HALF(1.0 - 0.45 * F.storm.x);
                cc += vec3<HALF>(HALF(0.7), HALF(0.75), HALF(1.0)) * HALF(F.storm.z);
                let fade = HALF(smoothstep(0.012, 0.16, dir.y) * (1.0 - smoothstep(3500.0, 9000.0, t)));
                c = mix(c, cc, d * fade);
            }
        }
    }
    return c;
}

// Both passes need the slope at the *same* patch of water. Keeping it
// in world space holds a wave still while the swimmer turns their head.
fn surface_slope(rel: vec3<f32>) -> vec3<f32> {
    let p = world_xz(rel);
    let time = F.cam_frac.w;
    let swell = textureSampleLevel(noise_tex, noise_smp, p * 0.125 + time * vec2<f32>(0.016, 0.006), 0.0).rg - 0.5;
    let chop = textureSampleLevel(noise_tex, noise_smp, p.yx * 0.3125 + time * vec2<f32>(-0.017, 0.029), 0.0).gr - 0.5;
    // The undulating normal describes ripples on a level mesh. Limit
    // the slope so crests don't transmit the shore far below the rim.
    let scale = (0.85 + 0.30 * F.weather.x) * smoothstep(0.015, 0.48, F.r0.w);
    let slope = (swell * 0.22 + chop * 0.15) * scale;
    let w = slope * inverseSqrt(1.0 + dot(slope, slope) * 2304.0);
    return normalize(vec3<f32>(w.x, 1.0, w.y));
}

// Snell's law about the local normal. W is the cosine of the emerging
// ray, or zero for total internal reflection at a grazing angle.
fn air_ray(dir: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let c = max(dot(dir, n), 0.0);
    let out_cos = sqrt(max(0.0, 1.0 - (16.0 / 9.0) * (1.0 - c * c)));
    let ray = (dir - n * c) * (4.0 / 3.0) + n * out_cos;
    return vec4<f32>(normalize(vec3<f32>(ray.x, max(ray.y, 0.0001), ray.z)), out_cos);
}

@fragment
fn fs_sky(i: VOut) -> OpaqueOutput {
    let h = F.inv_view_proj * vec4<f32>(i.ndc, 0.5, 1.0);
    let dir = normalize(h.xyz / h.w);
    if F.weather.z > 1.5 { return opaque_output(settle_half(fog(vec3<HALF>(HALF(0.0)), dir * 400.0), i.pos.xy)); }
    if F.weather.z > 0.5 {
        if dir.y > 0.35 {
            let d = F.r0.w / dir.y;
            let rel = dir * d;
            let air = air_ray(dir, surface_slope(rel));
            if air.w > 0.0 {
                return opaque_output(settle_half(water_fog(sky_full(air.xyz, true, rel), d, F.r0.w), i.pos.xy));
            }
        }
        return opaque_output(settle_half(water_fog(vec3<HALF>(HALF(0.0)), 240.0, F.r0.w), i.pos.xy));
    }
    return opaque_output(settle_half(sky_full(dir, true, vec3<f32>(0.0)), i.pos.xy));
}
