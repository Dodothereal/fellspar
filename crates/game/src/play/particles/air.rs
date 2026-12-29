//! Local air currents share the block probes used by leaves and flames.

use super::*;
use fellspar_core::worldgen::surface::Biome;

impl Particles {
    pub fn ambient(&mut self, w: &World, eye: DVec3, night: bool, dt: f32) {
        // A smaller volume keeps nearby foliage as lively with fewer probes.
        // Carry fractions so high refresh rates don't change the emission rate.
        self.probes += dt.clamp(0.0, 0.1) * 240.0 * self.density;
        let tries = self.probes as usize;
        self.probes -= tries as f32;
        let realm = w.generator.dimension;
        // Leave the rising embers room to climb through the player's view.
        let reach = match realm {
            Dimension::Surface => vec3(11.0, 5.0, 11.0),
            Dimension::Cinder => vec3(9.0, 1.8, 9.0),
            Dimension::Aether => vec3(9.0, 3.8, 9.0),
        };
        for _ in 0..tries {
            if self.list.len() == MOST {
                break;
            }
            let p = eye + (vec3(self.n(), self.n(), self.n()) * reach).as_dvec3();
            let c = p.floor().as_ivec3();
            let mid = c.as_dvec3() + 0.5;
            match id_of(w.get(c.x, c.y, c.z)) {
                id::WICK => self.sparks(mid + DVec3::Y * 0.12, 1, 0.06, 0.35, 0xFFB04A, 0.6, 0.035, -0.6),
                id::KILN_LIT if self.f() < 0.5 => self.sparks(mid + DVec3::Y * 0.6, 1, 0.12, 0.7, 0xFF8A3A, 1.1, 0.04, -0.4),
                id::EMBERFLOW if self.f() < 0.25 && w.get(c.x, c.y + 1, c.z) == id::AIR => {
                    self.sparks(mid + DVec3::Y * 0.4, 1, 0.5, 2.2, 0xFF9A3C, 1.6, 0.05, 2.0);
                }
                i @ (id::LANTERN_LEAF | id::DUSK_LEAF | id::CINDER_LEAF | id::BLOSSOM_LEAF..=id::PLUM_LEAF) => {
                    let petal = i == id::BLOSSOM_LEAF;
                    let chance = if petal { 0.16 } else { 0.05 };
                    if self.f() >= chance || w.get(c.x, c.y - 1, c.z) != id::AIR { continue; }
                    let at = mid - DVec3::Y * 0.55;
                    if i == id::PLUM_LEAF && night {
                        self.sparks(at, 1, 0.16, -0.22, 0xD6ACFF, 4.0, 0.05, 0.18);
                        continue;
                    }
                    let layer = reg().tex[i as usize][0] as u32;
                    let mut vel = vec3(self.n() * 0.5, -0.5, self.n() * 0.5);
                    if petal { vel.x += 0.8; }
                    let leaf = Form::Leaf { layer, u: self.f() * 0.8, v: self.f() * 0.8 };
                    let spin = self.f() * TAU;
                    let size = if petal { 0.085 } else { 0.13 };
                    self.list.push(Speck { gravity: 0.7, drag: 0.9, spin, ..Speck::new(leaf, at, vel, 6.0, size) });
                }
                id::GLOWCAP | id::GLOWMOSS | id::HANGING_VINE | id::DUSKBELL if self.f() < 0.35 => {
                    self.sparks(mid + DVec3::Y * 0.3, 1, 0.12, 0.10, 0x7CF5DC, 3.2, 0.030, -0.03);
                }
                id::AIR if realm != Dimension::Surface && self.f() < 0.025 => {
                    // Start in open air, away from the viewer. Keep the fractional
                    // position so slow drifts never reveal the block grid.
                    if p.distance_squared(eye) > 4.0 {
                        self.drift(realm, p);
                    }
                }
                id::WATER | id::SEA_RIBBON | id::FAN_CORAL if realm == Dimension::Surface && self.f() < 0.02 => {
                    let tint = match w.biome_at(c.x, c.z) {
                        Biome::KelpForest => 0x93EBA8,
                        Biome::PrismReef => if self.f() < 0.5 { 0x78F5FF } else { 0xFFA8CD },
                        _ => continue,
                    };
                    // Leave a cell overhead so plankton stays below the waves.
                    if fellspar_core::mesh::fluid_in(w.get(c.x, c.y + 1, c.z)) == Some(id::WATER) {
                        self.sparks(p, 1, 0.08, 0.18, tint, 3.2, 0.035, -0.04);
                    }
                }
                id::AIR if realm == Dimension::Surface && self.f() < 0.035
                    && (-1..4).contains(&(c.y - w.sky_at(c.x, c.z))) => {
                    self.surface_air(w.biome_at(c.x, c.z), p, night);
                }
                _ => {}
            }
        }
    }

    fn surface_air(&mut self, biome: Biome, p: DVec3, night: bool) {
        // Wind carries grit sideways, while ash and loose powder settle.
        // Dust takes the local light, so it darkens naturally at night.
        let drift = match biome {
            Biome::RedCanyon => Some((0xDA8961, 0.02)),
            Biome::Sunsteppe => Some((0xE2C37E, 0.0)),
            Biome::AshBarrens => Some((0xA29B9F, 0.36)),
            Biome::SilverTaiga => Some((0xD4E7F5, 0.28)),
            Biome::ChalkDowns if !night => Some((0xF5EAC9, 0.09)),
            Biome::HeatherMoors if !night => Some((0xEAC2E0, 0.11)),
            _ => None,
        };
        if let Some((tint, fall)) = drift {
            let vel = vec3(0.55 + self.f() * 0.45, self.n() * 0.08 - fall, -0.18);
            let mut dust = Speck::new(Form::Dust, p, vel, 2.8, 0.04 + self.f() * 0.04);
            dust.spin = self.f() * TAU;
            dust.tint = rgb(tint);
            self.list.push(dust);
            return;
        }
        let hue = match biome {
            Biome::GlassDesert => 0x7DF5DA,
            Biome::GlacierBasin => 0xC2F3FF,
            Biome::MoonGrove => 0xD6ACFF,
            Biome::KelpForest | Biome::PrismReef => return,
            _ if !night || biome.cold() || biome.arid() => return,
            Biome::Mirefen | Biome::WillowMarsh => 0x7CF5CF,
            Biome::Emberfall | Biome::Amberwood => 0xFFCE65,
            Biome::BlossomVale => 0xFFB4C3,
            Biome::CloudForest | Biome::MossKarst => 0xA0F6BA,
            Biome::HeatherMoors => 0xE8B4F7,
            _ => 0xDEFA87,
        };
        self.sparks(p, 1, 0.35, 0.05, hue, 4.0, 0.035, -0.02);
    }

    fn drift(&mut self, realm: Dimension, pos: DVec3) {
        let spin = self.f() * TAU;
        let life = 2.6 + self.f() * 1.8;
        let size = 0.036 + self.f() * 0.03;
        let mut s = match realm {
            Dimension::Cinder => {
                let vel = vec3(self.n() * 0.12, 0.42 + self.f() * 0.55, self.n() * 0.11);
                let mut ember = Speck::new(Form::Ember, pos, vel, life, size);
                ember.tint = rgb(if self.f() < 0.45 { 0xFFCA55 } else { 0xFF8026 });
                ember
            }
            Dimension::Aether => {
                let vel = vec3(0.32 + self.f() * 0.4, self.n() * 0.10, -0.18);
                let mut mote = Speck::new(Form::Mote, pos, vel, life, size);
                mote.tint = rgb(if self.f() < 0.4 { 0xC4A5FF } else { 0x85F5EF });
                mote
            }
            Dimension::Surface => return,
        };
        s.spin = spin;
        self.list.push(s);
    }

    /// Rain or snow around the camera. Each drop is a function of time.
    pub fn weather(&self, stage: &mut Stage, w: &World, eye: DVec3, clock: f32, [rain, snow]: [f32; 2], face: Quat) {
        let amount = rain.max(snow) * self.density;
        if amount < 0.03 { return; }
        let flakes = snow > rain;
        let count = (amount * if flakes { 900.0 } else { 800.0 }) as i32;
        let layer = skin_layer(if flakes { Skin::Puff } else { Skin::Plain });
        let forward = face * Vec3::NEG_Z;
        let old_light = stage.light;
        stage.light = Vec4::X;
        // All flakes in a frame share the same camera-facing basis.
        let basis = if flakes { Mat4::from_quat(face) } else { Mat4::IDENTITY };
        let wrap = |v: f64, base: f64| base + ((v - base) / 34.0).round() * 34.0;
        let mut emit = |i: usize, seed: &WeatherSeed| {
            let drift = if flakes { (clock * 0.7 + i as f32).sin() as f64 * 0.8 } else { 0.0 };
            let x = wrap(eye.x, seed.x) + drift;
            let z = wrap(eye.z, seed.z) + drift * 0.6;
            let speed = if flakes { seed.snow_speed } else { seed.rain_speed };
            let fall = (clock * speed + seed.height) as f64;
            let y = eye.y + 13.0 - wrap_height(fall + eye.y);
            let rel = (DVec3::new(x, y, z) - eye).as_vec3();
            let depth = rel.dot(forward);
            if depth <= 0.35 || y < w.sky_at(x.floor() as i32, z.floor() as i32) as f64 {
                return;
            }
            stage.at = basis;
            stage.at.w_axis = rel.extend(1.0);
            if flakes {
                let size = seed.snow_size.min((depth - 0.35) * 0.015);
                stage.card(Vec3::ZERO, glam::Vec2::splat(size), layer, rgb(0xE2EFFF));
            } else {
                let size = vec3(0.012, 0.62, 0.012) * ((depth - 0.35) * 0.22).min(1.0);
                stage.push(Vec3::ZERO, size, all_faces(layer), rgb(0xA8C8DC), Vec4::ZERO, 0);
            }
        };
        let seeds = weather_seeds();
        for (i, seed) in seeds.iter().take(count.max(0) as usize).enumerate() { emit(i, seed); }
        // A modified save can carry a storm strength above the normal range.
        // Generate the uncommon tail exactly as before rather than capping it.
        for i in seeds.len() as i32..count { emit(i as usize, &weather_seed(i)); }
        stage.at = Mat4::IDENTITY;
        stage.light = old_light;
    }
}

struct WeatherSeed {
    x: f64, z: f64, height: f32, snow_speed: f32, rain_speed: f32, snow_size: f32,
}

fn weather_seeds() -> &'static [WeatherSeed; 900] {
    static SEEDS: std::sync::OnceLock<Box<[WeatherSeed; 900]>> = std::sync::OnceLock::new();
    SEEDS.get_or_init(|| Box::new(std::array::from_fn(|i| weather_seed(i as i32))))
}

fn weather_seed(i: i32) -> WeatherSeed {
    let h = mix(i, 11, 0, 0x5EA5);
    let f = unit(h.rotate_left(5));
    WeatherSeed {
        x: unit(h) as f64 * 34.0, z: unit(h.rotate_left(11)) as f64 * 34.0,
        height: unit(h.rotate_left(19)) * 34.0, snow_speed: 1.6 + f * 0.9,
        rain_speed: 17.0 + f * 5.0, snow_size: 0.035 + f * 0.035,
    }
}

/// Exact x.rem_euclid(26.0) without a libm remainder call in ordinary worlds.
/// The integral product is exact below 2^48 and subtraction is exact by
/// Sterbenz; guard a quotient rounded over a multiple before fixing the sign.
#[inline]
pub(super) fn wrap_height(x: f64) -> f64 {
    if x.abs() >= (1u64 << 48) as f64 || !x.is_finite() { return x.rem_euclid(26.0); }
    let mut r = x - (x / 26.0).trunc() * 26.0;
    if x > 0.0 && r < 0.0 { r += 26.0; }
    if x < 0.0 && r > 0.0 { r -= 26.0; }
    // Preserve the sign of -0 % 26 and of exact negative multiples.
    if r == 0.0 { return 0.0f64.copysign(x); }
    if r < 0.0 { r + 26.0 } else { r }
}

#[test]
fn surface_accents_follow_the_ground_and_time_of_day() {
    let mut effects = Particles::default();
    for b in [Biome::Sunmead, Biome::KelpForest, Biome::PrismReef] {
        effects.surface_air(b, DVec3::ZERO, false);
    }
    effects.surface_air(Biome::KelpForest, DVec3::ZERO, true);
    assert_eq!(effects.len(), 0);
    effects.surface_air(Biome::AshBarrens, DVec3::ZERO, false);
    effects.surface_air(Biome::HeatherMoors, DVec3::ZERO, false);
    effects.surface_air(Biome::HeatherMoors, DVec3::ZERO, true);
    effects.surface_air(Biome::MoonGrove, DVec3::ZERO, true);
    assert_eq!(effects.len(), 4);
    assert!(matches!(effects.list[0].form, Form::Dust) && effects.list[0].vel.y < 0.0);
    assert!(matches!(effects.list[1].form, Form::Dust));
    assert!(matches!(effects.list[2].form, Form::Spark));
    assert_ne!(effects.list[2].tint, effects.list[3].tint);
}
