// Underwater glint is used whether or not a ray can escape the surface.
fn internal_glint(view: vec3<f32>, n: vec3<f32>, sky: HALF, d: f32, rel_y: f32) -> vec3<HALF> {
    let g1 = max(dot(reflect(view, n), -F.light_dir.xyz), 0.0);
    let g2 = g1 * g1; let g4 = g2 * g2; let g8 = g4 * g4; let g16 = g8 * g8;
    let glint = HALF(g16 * g4 * g2);
    let inside = vec3<HALF>(HALF(0.02), HALF(0.15), HALF(0.20)) * (vec3<HALF>(F.ambient_up.rgb) + vec3<HALF>(F.light_color.rgb) * glint * HALF(0.24)) * (sky + HALF(0.06));
    return water_fog(inside, d, rel_y);
}

fn water(i: WOut, front: bool, rel: vec3<f32>, face: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec3<HALF> {
    let d = length(rel);
    let view = rel / d;
    var n = face_normal(face);
    let underside = F.weather.z == 1.0 && face == 2u;
    if underside {
        n = surface_slope(rel);
    } else if face == 2u {
        let w = waves(i.uv, d, dx, dy);
        n = normalize(vec3<f32>(w.x, 1.0, -w.y));
    } else if face != 3u {
        let q = i.uv + vec2<f32>(0.0, F.cam_frac.w * 2.6);
        let scale = vec2<f32>(0.7, 0.25);
        let w = (textureSampleGrad(surface_tex, wave_smp, q * scale, i32(LAYER_WATER), dx * scale, dy * scale).xy - 0.5) * 0.9;
        n = normalize(n + axis_u(face) * w.x + vec3<f32>(0.0, w.y, 0.0));
    }
    if !front { n = -n; }
    let sky = light_curve(i.light.x);
    var air = vec4<f32>(0.0);
    var underside_window = HALF(0.0);
    if underside {
        let up = clamp(abs(dot(view, n)), 0.0, 1.0);
        air = air_ray(view, -n);
        underside_window = HALF(transmission(up, air.w));
        if underside_window == HALF(0.0) {
            if F.cam_block.w == 2 && abs(world_y(rel) - F.mirror_eye.w) < 0.08 {
                let flat = vec3<f32>(view.x, -view.y, view.z);
                return landscape(normalize(mix(flat, reflect(view, n), 0.78)));
            }
            return internal_glint(view, n, sky, d, rel.y);
        }
    }
    let uv = i.pos.xy * F.viewport.zw;

    // What lies behind, bent by the surface.
    let bend = select(n.xz * 0.045 / (1.0 + d * 0.06), vec2<f32>(0.0), underside);
    let bent = clamp(uv + bend, vec2<f32>(0.001), vec2<f32>(0.999));
    var bd = depth_at(bent);
    let blocked = bd > i.pos.z;
    let buv = select(bent, uv, blocked);
    if blocked { bd = depth_at(uv); }
    let behind = vec3<HALF>(textureSampleLevel(scene_color, scene_smp, buv, 0.0).rgb);

    if F.weather.z > 1.5 { return mix(vec3<HALF>(HALF(1.6), HALF(0.36), HALF(0.04)), behind, HALF(exp(-d * 1.1))); }
    if F.weather.z > 0.5 {
        let up = clamp(abs(dot(view, n)), 0.0, 1.0);
        var window = HALF(smoothstep(0.596, 0.71, up));
        var transmitted = behind;
        if face == 2u {
            window = underside_window;
            if window > HALF(0.0) { transmitted = through_surface(uv, rel, air.xyz, behind, bd); }
        }
        if F.cam_block.w == 2 && face == 2u && abs(world_y(rel) - F.mirror_eye.w) < 0.08 {
            if window == HALF(1.0) { return transmitted; }
            let flat = vec3<f32>(view.x, -view.y, view.z);
            let bounce = landscape(normalize(mix(flat, reflect(view, n), 0.78)));
            return mix(bounce, transmitted, window);
        }
        return mix(internal_glint(view, n, sky, d, rel.y), transmitted, window * HALF(0.965));
    }

    let px = buv * F.viewport.xy;
    let ray = F.r0.xyz + F.rx.xyz * px.x + F.ry.xyz * px.y;
    let floor_d = length(ray) * (F.view_proj[3].z / max(bd, 1e-7));
    let thick = select(max(floor_d - d, 0.0), 400.0, bd <= 0.0);
    let l = F.light_dir.xyz;
    var sh = HALF(0.0);
    if i.light.x > HALF(0.35) {
        sh = HALF(sun_shadow(rel, vec3<f32>(0.0, 1.0, 0.0), i.pos.xy) * cloud_shade(rel) * smoothstep(0.35, 0.85, f32(i.light.x)));
    }
    let glow = light_curve_v3(i.light.yzw);
    let absorb = vec3<HALF>(exp(-thick * vec3<f32>(0.42, 0.115, 0.085)));
    let amb_up = vec3<HALF>(F.ambient_up.rgb);
    let lc = vec3<HALF>(F.light_color.rgb);
    let body = (amb_up * sky + lc * HALF(max(l.y, 0.0) * 0.30) * sh + glow * HALF(0.9)) * vec3<HALF>(HALF(0.018), HALF(0.135), HALF(0.150));
    var c = behind * absorb + body * (vec3<HALF>(HALF(1.0)) - absorb);

    let cosv = HALF(clamp(dot(-view, n), 0.0, 1.0));
    let rim = HALF(1.0) - cosv;
    let fres = HALF(0.044) + HALF(0.956) * (rim * rim) * rim * (HALF(0.50) + HALF(0.50) * rim);
    var r = reflect(view, n);
    r.y = min(abs(r.y) + 0.005, 1.0);
    var refl: vec3<HALF>;
    if F.cam_block.w == 2 && face == 2u && abs(world_y(rel) - F.mirror_eye.w) < 0.08 {
        let flat = vec3<f32>(view.x, -view.y, view.z);
        refl = landscape(normalize(mix(flat, r, 0.38)));
    } else {
        refl = sky_full(normalize(r), true, vec3<f32>(0.0, 2.0 * rel.y, 0.0));
        if F.cam_block.w >= 1 && face == 2u && d < 260.0 {
            let m = vec4<HALF>(mirror(rel, r, i.pos));
            refl = mix(refl, m.rgb, m.a * HALF(1.0 - smoothstep(180.0, 260.0, d)));
        }
    }
    c = mix(c, refl * mix(HALF(0.12), HALF(1.0), HALF(smoothstep(0.015, 0.55, f32(sky)))), fres);
    let h = normalize(l - view);
    let nh = max(dot(n, h), 0.0);
    let nh2 = nh * nh; let nh4 = nh2 * nh2; let nh8 = nh4 * nh4; let nh16 = nh8 * nh8;
    let nh32 = nh16 * nh16; let nh64 = nh32 * nh32; let nh128 = nh64 * nh64; let nh256 = nh128 * nh128;
    c += lc * HALF(nh256 * nh128 * nh64 * nh32 * 5.0) * sh;

    // Foam where the water is thin, breaking with the swell.
    if face == 2u && d < 220.0 && thick < 1.1 {
        let f = textureSampleLevel(noise_tex, noise_smp, i.uv * 0.11 + F.cam_frac.w * 0.012, 0.0).g;
        let edge = HALF(1.0 - smoothstep(0.0, 0.75, thick + f * 0.9 - 0.35));
        c = mix(c, (amb_up * sky + lc * HALF(0.35) * sh + glow) * HALF(0.75), edge * HALF(0.55));
    }
    return fog(c, rel);
}
