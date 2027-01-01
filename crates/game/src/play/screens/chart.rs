//! Survey on a worker. Panning reprojects the previous picture until the
//! latest one is ready, with at most one survey in flight per map.
use super::*;
use fellspar_core::worldgen::Generator;
use fellspar_core::worldgen::surface::Biome;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Copy, Clone, PartialEq, Eq)]
struct Area {
    x: i32,
    z: i32,
    zoom: i32,
    seen: usize,
}

impl Area {
    fn per(self) -> f32 { 2f32.powi(self.zoom) }
    fn centre(self) -> Vec2 { vec2(self.x as f32, self.z as f32) * self.per() }
}

struct Place {
    x: i32,
    z: i32,
    name: &'static str,
}

struct Survey {
    area: Area,
    pixels: Vec<u8>,
    places: Vec<Place>,
}

#[derive(Default)]
pub(super) struct Chart {
    drawn: Option<Area>,
    places: Vec<Place>,
    job: Option<Receiver<Survey>>,
    drag: Option<Vec2>,
    pub(super) zoom: i32,
    pub(super) centre: Vec2,
}

impl Chart {
    pub(super) fn ready(&self) -> bool {
        self.drawn.is_some() && self.job.is_none()
    }

    pub(super) fn reset(&mut self, p: Vec2) {
        self.centre = p;
        self.drag = None;
    }

    fn survey(&mut self, ui: &mut Ui, gpu: &Gpu, s: &Session) {
        let sim = &s.sim;
        let per = 2f32.powi(self.zoom);
        let mask = sim.player.mode == Mode::Wander;
        let area = Area {
            x: (self.centre.x / per).round() as i32, z: (self.centre.y / per).round() as i32, zoom: self.zoom,
            seen: if mask { sim.chart_seen.len() } else { usize::MAX },
        };
        if let Some(recv) = &self.job {
            match recv.try_recv() {
                Ok(Survey { area: key, pixels, places }) => {
                    // A completed intermediate image also makes rapid dragging
                    // feel continuous when the latest centre has already moved.
                    ui.set_chart(gpu, &pixels);
                    self.drawn = Some(key);
                    self.places = places;
                    self.job = None;
                }
                Err(TryRecvError::Disconnected) => self.job = None,
                Err(TryRecvError::Empty) => (),
            }
        }
        if self.job.is_none() && self.drawn != Some(area) {
            let g = sim.world.generator.clone();
            let seen = mask.then(|| sim.chart_seen.clone());
            let (send, receive) = mpsc::channel();
            self.job = Some(receive);
            rayon::spawn(move || {
                let centre = area.centre();
                let pixels = survey(&g, centre.x as f64, centre.y as f64, per as f64, seen.as_ref());
                let mut places = Vec::new();
                // Survey markers only at scales where individual buildings
                // can be picked without a wall of overlapping icons.
                if area.zoom <= 2 {
                    let span = (CHART as f32 * per) as i32;
                    g.landmarks(centre.x as i32 - span / 2, centre.y as i32 - span / 2, span, |x, z, name| {
                        if seen.as_ref().is_none_or(|cells| cells.contains(&(x.div_euclid(64), z.div_euclid(64)))) {
                            places.push(Place { x, z, name });
                        }
                    });
                }
                let _ = send.send(Survey { area, pixels, places });
            });
        }
    }

    pub(super) fn draw(&mut self, ui: &mut Ui, gpu: &Gpu, l: TravelLayout, s: &Session) -> Travel {
        let mut action = Travel::Stay;
        let r = l.left;
        let m = l.map();
        let p = &s.sim.player;
        let d = s.sim.dimension();
        ui.text(gpu, Face::Display, 32.0, vec2(m.x, r.y + 19.0), ink::TYPE, "World atlas");
        ui.text_right(gpu, Face::Bold, 23.0, vec2(m.x + m.w, r.y + 26.0), ink::RUST, d.name());
        let y = r.y + r.h - 68.0;
        for (i, (name, pos)) in [("You", p.pos), ("Home", p.spawn)].into_iter().enumerate() {
            if ui.button(gpu, Rect::new(m.x + i as f32 * 105.0, y, 98.0, 44.0), name, true) {
                self.reset(vec2(pos.x as f32, pos.z as f32));
            }
        }
        if ui.button(gpu, Rect::new(m.x + m.w - 104.0, y, 48.0, 44.0), "-", self.zoom < 6) { self.zoom += 1; }
        if ui.button(gpu, Rect::new(m.x + m.w - 48.0, y, 48.0, 44.0), "+", self.zoom > -2) { self.zoom -= 1; }
        let flag = s.sim.pin.map(|(x, z)| vec2(x as f32 + 0.5, z as f32 + 0.5));
        if let Some(point) = flag {
            let focus = Rect::new(m.x + 212.0, y, 80.0, 44.0);
            let clear = Rect { x: focus.x + 88.0, w: 96.0, ..focus };
            if ui.button(gpu, focus, "Pin", true) { self.reset(point); }
            if ui.button(gpu, clear, "Clear", true) { action = Travel::Mark(None); }
            if ui.hover(focus) {
                ui.tip(vec![("Centre on your pin".into(), ink::PAPER)]);
            } else if ui.hover(clear) {
                ui.tip(vec![("Remove this pin".into(), ink::PAPER)]);
            }
        }
        let hot = ui.hover(m);
        if hot && ui.mouse.wheel != 0.0 {
            let z = (self.zoom - ui.mouse.wheel.signum() as i32).clamp(-2, 6);
            let k = (ui.mouse.at - m.mid()) / m.w * CHART as f32;
            self.centre += k * (2f32.powi(self.zoom) - 2f32.powi(z));
            self.zoom = z;
        }
        if hot && ui.mouse.pressed { self.drag = Some(ui.mouse.at); }
        if !ui.mouse.down { self.drag = None; }
        let span = CHART as f32 * 2f32.powi(self.zoom);
        let scale = m.w / span;
        if let Some(from) = self.drag {
            self.centre -= (ui.mouse.at - from) / scale;
            self.drag = Some(ui.mouse.at);
        }
        self.centre = self.centre.clamp(Vec2::splat(-30_000_000.0), Vec2::splat(30_000_000.0));
        self.survey(ui, gpu, s);
        ui.bevel(m.inset(-5.0), ink::NIGHT, true);
        let clip = ui.push_clip(m);
        if let Some(k) = self.drawn {
            let w = CHART as f32 * k.per() * scale;
            let at = m.mid() + (k.centre() - self.centre) * scale - Vec2::splat(w * 0.5);
            ui.chart(Rect::new(at.x, at.y, w, w), [0.0, 0.0, 1.0, 1.0], 0.0);
        } else {
            ui.text_mid(gpu, Face::Body, 22.0, m.mid() + vec2(0.0, 50.0), ink::MUTED, "Drawing terrain...");
        }
        let at = |x: f64, z: f64| m.mid() + (vec2(x as f32, z as f32) - self.centre) * scale;
        let here = at(p.pos.x, p.pos.z);
        let home = at(p.spawn.x, p.spawn.z);
        let mut nearest = 20.0;
        let mut pin = None;
        for place in &self.places {
            let c = at(place.x as f64 + 0.5, place.z as f64 + 0.5);
            if !m.has(c) { continue; }
            let tint = color(d).mix(ink::WHITE, 0.4);
            // A crenellated tower for settlements. Distinct from a waystone.
            for (edge, col) in [(2.0, ink::NIGHT), (0.0, tint)] {
                ui.rect(Rect::new(c.x - 6.0, c.y - 3.0, 12.0, 10.0).inset(-edge), col);
                for i in [-6.0, -1.0, 4.0] {
                    ui.rect(Rect::new(c.x + i, c.y - 7.0, 3.0, 5.0).inset(-edge), col);
                }
            }
            ui.rect(Rect::new(c.x - 2.0, c.y + 2.0, 4.0, 5.0), ink::NIGHT);
            let dist = c.distance(ui.mouse.at);
            if dist < nearest {
                nearest = dist;
                pin = Some((place.name.to_owned(), place.x, place.z));
            }
        }
        for (q, name) in s.sim.waystones() {
            let c = at(q.0 as f64 + 0.5, q.2 as f64 + 0.5);
            if !m.has(c) { continue; }
            marker(ui, c, ink::TIDE);
            let dist = c.distance(ui.mouse.at);
            if dist < nearest {
                nearest = dist;
                pin = Some((name, q.0, q.2));
            }
        }
        let mut parked_at_home = false;
        for (i, v) in s.sim.fleet.vehicles().iter().enumerate() {
            if s.sim.fleet.occupied(i) { continue; }
            let pos = v.at.pos;
            let c = at(pos.x, pos.z);
            if !m.has(c) { continue; }
            parked_at_home |= home.distance(c) < 52.0;
            vehicle_marker(ui, c, v.kind.aircraft());
            let dist = c.distance(ui.mouse.at);
            if dist < nearest {
                nearest = dist;
                let b = pos.floor().as_ivec3();
                pin = Some((format!("{}   Y {}", v.kind.name(), b.y), b.x, b.z));
            }
        }
        if m.has(home) {
            if here.distance(home) > 14.0 && !parked_at_home { marker(ui, home, ink::AMBER); }
            let w = ui.width(Face::Bold, 19.0, "Home");
            let x = (home.x + 14.0).clamp(m.x + 5.0, m.x + m.w - w - 5.0);
            let offset = if !parked_at_home { -12.0 } else if home.y - m.y < 48.0 { 20.0 } else { -44.0 };
            let y = (home.y + offset).clamp(m.y + 3.0, m.y + m.h - 26.0);
            ui.text_over(gpu, Face::Bold, 19.0, vec2(x, y), ink::AMBER, "Home");
        }
        if let Some(drop) = s.sim.lost_pack() {
            let c = at(drop.pos.x, drop.pos.z);
            if m.has(c) {
                let badge = c - vec2(0.0, 21.0);
                ui.rect(Rect::new(c.x - 1.0, c.y - 14.0, 2.0, 14.0), ink::AMBER);
                ui.bevel(Rect::new(badge.x - 13.0, badge.y - 10.0, 26.0, 20.0), ink::AMBER, false);
                ui.rect(Rect::new(badge.x - 12.0, badge.y - 1.0, 24.0, 2.0), ink::NIGHT);
                ui.rect(Rect::new(badge.x - 3.0, badge.y - 3.0, 6.0, 6.0), ink::WHITE);
                if ui.mouse.at.distance(badge) < 15.0 || ui.mouse.at.distance(c) < 10.0 {
                    let b = drop.pos.floor().as_ivec3();
                    pin = Some((format!("Pack   Y {}", b.y), b.x, b.z));
                }
            }
        }
        if m.has(here) {
            let dir = vec2(p.yaw.sin(), -p.yaw.cos());
            for (margin, tint) in [(2.0, ink::NIGHT), (0.0, ink::WHITE)] {
                for j in 0..6 {
                    let r = 6.0 - j as f32 + margin;
                    let a = here + (j as f32 * 2.5 + 2.0) * dir;
                    ui.rect(Rect::new(a.x - r, a.y - r, 2.0 * r, 2.0 * r), tint);
                }
            }
            ui.rect(Rect::new(here.x - 4.0, here.y - 4.0, 8.0, 8.0), ink::EMBER);
        }
        let f = if hot { (ui.mouse.at - m.mid()) / scale + self.centre } else { vec2(p.pos.x as f32, p.pos.z as f32) };
        let mut hovered_flag = false;
        if let Some(point) = flag {
            let c = m.mid() + (point - self.centre) * scale;
            if m.has(c) {
                for (edge, tint) in [(2.0, ink::NIGHT), (0.0, ink::WHITE)] {
                    ui.rect(Rect::new(c.x - 1.5, c.y - 27.0, 3.0, 27.0).inset(-edge), tint);
                    ui.rect(Rect::new(c.x, c.y - 27.0, 16.0, 11.0).inset(-edge), if edge > 0.0 { tint } else { ink::EMBER });
                }
                ui.rect(Rect::new(c.x + 2.0, c.y - 26.0, 12.0, 2.0), ink::PAPER);
                hovered_flag = c.distance(ui.mouse.at) < 11.0 || Rect::new(c.x - 4.0, c.y - 31.0, 23.0, 32.0).has(ui.mouse.at);
            }
        }
        if hot && !ui.captured {
            let target = pin.as_ref().map(|&(_, x, z)| (x, z)).unwrap_or_else(|| {
                let b = f.floor().clamp(Vec2::splat(-30_000_000.0), Vec2::splat(30_000_000.0));
                (b.x as i32, b.y as i32)
            });
            if ui.mouse.alt_pressed {
                action = Travel::Mark((!hovered_flag).then_some(target));
                ui.captured = true;
            } else if hovered_flag {
                if let Some((x, z)) = s.sim.pin {
                    ui.tip(vec![("Your pin".into(), ink::EMBER), (format!("X {x}   Z {z}"), ink::PAPER), ("Right click to remove".into(), ink::MUTED)]);
                }
            } else if let Some((name, x, z)) = pin {
                ui.tip(vec![(name, ink::TIDE), (format!("X {x}   Z {z}"), ink::PAPER), ("Right click to pin".into(), ink::MUTED)]);
            }
        }
        let north = vec2(m.x + m.w - 24.0, m.y + 26.0);
        ui.rect(Rect::new(north.x - 16.0, north.y - 17.0, 32.0, 34.0), ink::NIGHT.a(0.82));
        ui.text_mid(gpu, Face::Bold, 22.0, north, ink::WHITE, "N");
        let span_label = format!("{} blocks", span as i32 / 4);
        let sw = m.w * 0.25;
        let (sx, sy) = (m.x + 12.0, m.y + m.h - 13.0);
        ui.rect(Rect::new(sx - 5.0, sy - 30.0, sw + 10.0, 36.0), ink::NIGHT.a(0.72));
        ui.text_mid(gpu, Face::Body, 17.0, vec2(sx + sw * 0.5, sy - 18.0), ink::PAPER, &span_label);
        ui.rect(Rect::new(sx, sy, sw, 2.0), ink::WHITE);
        for x in [sx, sx + sw - 2.0] { ui.rect(Rect::new(x, sy - 5.0, 2.0, 5.0), ink::WHITE); }
        ui.pop_clip(clip);
        let known = p.mode == Mode::Shape || s.sim.chart_seen.contains(&((f.x / 64.0).floor() as i32, (f.y / 64.0).floor() as i32));
        let name = if known {
            let t = s.sim.world.generator.surface(f.x as f64, f.y as f64, 1.0, 5);
            d.biome_name(Biome::from_u8(t.biome[0]))
        } else { "Uncharted" };
        let info = m.y + m.h + 12.0;
        ui.text(gpu, Face::Bold, 19.0, vec2(m.x, info), ink::TYPE, name);
        ui.text_right(gpu, Face::Body, 19.0, vec2(m.x + m.w, info), ink::NOTE, &format!("X {}   Z {}", f.x.floor() as i32, f.y.floor() as i32));
        if flag.is_none() {
            ui.text_mid(gpu, Face::Body, 17.0, vec2(m.mid().x + 50.0, y + 9.0), ink::NOTE, "Drag to pan");
            ui.text_mid(gpu, Face::Body, 17.0, vec2(m.mid().x + 50.0, y + 32.0), ink::NOTE, "Right click to pin");
        }
        action
    }
}

fn vehicle_marker(ui: &mut Ui, c: Vec2, aircraft: bool) {
    let car = [(-8., -3., 16., 7.), (-5., -7., 10., 4.), (-7., 4., 4., 3.), (3., 4., 4., 3.)];
    let plane = [(-2., -9., 4., 17.), (-9., -2., 18., 4.), (-5., 6., 10., 3.), (-6., -4., 12., 3.)];
    for (edge, tint) in [(2.0, ink::NIGHT), (0.0, if aircraft { ink::TIDE } else { ink::AMBER })] {
        for (x,y,w,h) in if aircraft { plane } else { car } {
            ui.rect(Rect::new(c.x + x, c.y + y,w,h).inset(-edge), tint);
        }
    }
}

fn marker(ui: &mut Ui, at: Vec2, tint: Ink) {
    for (dy, w) in [(-8.0, 4.0), (-5.0, 7.0), (-2.0, 10.0), (1.0, 7.0), (4.0, 4.0)] {
        ui.rect(Rect::new(at.x - w, at.y + dy, w * 2.0, 5.0), ink::NIGHT);
        ui.rect(Rect::new(at.x - w + 2.0, at.y + dy + 1.0, w * 2.0 - 4.0, 3.0), tint);
    }
}

fn biome_ink(d: Dimension, b: Biome) -> [f32; 3] {
    let c: u32 = match d {
        Dimension::Aether => match b {
            Biome::Abyss => 0x425077,
            Biome::Highlands => 0x58BFAF,
            Biome::Duskwood => 0xA080C4,
            Biome::Crags => 0x988CB2,
            _ => 0xA8CFCD,
        },
        Dimension::Cinder => match b {
            Biome::River => 0xFC722E,
            Biome::Crags => 0x64505D,
            Biome::Emberfall => 0xAE5042,
            _ => 0x905E51,
        },
        Dimension::Surface => match b {
            Biome::Abyss => 0x1B3A5C,
            Biome::Shelf => 0x2A5F80,
            Biome::Shoals => 0x3E9AA0,
            Biome::River => 0x3F86A8,
            Biome::Beach => 0xE4CC9C,
            Biome::Sunmead => 0xB5B050,
            Biome::Duskwood => 0x6A5CA8,
            Biome::Emberfall => 0xC4683C,
            Biome::Mirefen => 0x64783F,
            Biome::OchreDunes => 0xDC9A5C,
            Biome::Saltpans => 0xECE4DE,
            Biome::Stairlands => 0xC07A48,
            Biome::Highlands => 0x46988A,
            Biome::Frostfell => 0xCFE0EA,
            Biome::Crags => 0x7E88A0,
            Biome::Whitecrown => 0xF4F8FC,
            Biome::BlossomVale => 0xE994A4,
            Biome::Amberwood => 0xDCAB39,
            Biome::WillowMarsh => 0x8FAE54,
            Biome::HeatherMoors => 0xAE78A6,
            Biome::CloudForest => 0x2D6A4D,
            Biome::MoonGrove => 0x804577,
            Biome::Sunsteppe => 0xC8AB6B,
            Biome::RedCanyon => 0xAD493C,
            Biome::GlassDesert => 0x83CAB6,
            Biome::AshBarrens => 0x625861,
            Biome::SilverTaiga => 0x85AAB9,
            Biome::GlacierBasin => 0x98D9F0,
            Biome::ChalkDowns => 0xC6D891,
            Biome::MossKarst => 0x529146,
            Biome::KelpForest => 0x186C72,
            Biome::PrismReef => 0x3CCACD,
        },
    };
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

/// Paint the chart straight from the terrain function.
fn survey(g: &Generator, cx: f64, cz: f64, per: f64, seen: Option<&rustc_hash::FxHashSet<(i32, i32)>>) -> Vec<u8> {
    use rayon::prelude::*;
    const T: usize = 64;
    let n = CHART as usize;
    let tiles: Vec<(usize, Vec<u8>)> = (0..(n / T) * (n / T))
        .into_par_iter()
        .map(|t| {
            let (tx, tz) = (t % (n / T) * T, t / (n / T) * T);
            // One extra sample for slopes; two calls would be needed for more.
            let x0 = cx + (tx as f64 - n as f64 * 0.5) * per;
            let z0 = cz + (tz as f64 - n as f64 * 0.5) * per;
            let mut out = vec![0u8; T * T * 4];
            for (qx, qz) in [(0, 0), (32, 0), (0, 32), (32, 32)] {
                let s = g.surface(x0 + qx as f64 * per, z0 + qz as f64 * per, per, 33);
                for z in 0..32 {
                    for x in 0..32 {
                        let i = z * 33 + x;
                        let b = Biome::from_u8(s.biome[i]);
                        let h = s.h[i];
                        let slope = ((h - s.h[i + 1]) + (h - s.h[i + 33])) / per as f32;
                        let mut c = biome_ink(g.dimension, b);
                        let shade = if h < 0.0 && g.dimension != Dimension::Surface { 1.0 } else if h < 0.0 { 1.0 + (h / 160.0).max(-0.45) } else { (1.0 + slope * 0.34).clamp(0.55, 1.35) * (0.90 + (h / 420.0).min(0.35)) };
                        // Contour every forty blocks of height
                        let line = h > 0.0 && ((h / 40.0).floor() != (s.h[i + 1] / 40.0).floor() || (h / 40.0).floor() != (s.h[i + 33] / 40.0).floor());
                        for v in &mut c {
                            *v *= shade * if line { 0.80 } else { 1.0 };
                        }
                        let (wx, wz) = (x0 + (qx + x) as f64 * per, z0 + (qz + z) as f64 * per);
                        let known = seen.is_none_or(|k| k.contains(&((wx / 64.0).floor() as i32, (wz / 64.0).floor() as i32)));
                        if !known {
                            // Hearsay: coasts and nothing more, on old paper.
                            let paper = if h < 0.0 { [104.0, 100.0, 92.0] } else { [134.0, 124.0, 104.0] };
                            let coast = (h < 0.0) != (s.h[i + 1] < 0.0) || (h < 0.0) != (s.h[i + 33] < 0.0);
                            c = paper.map(|v: f32| if coast { v * 0.6 } else { v * 0.86 });
                        }
                        let o = ((qz + z) * T + qx + x) * 4;
                        for k in 0..3 {
                            out[o + k] = c[k].clamp(0.0, 255.0) as u8;
                        }
                        out[o + 3] = 255;
                    }
                }
            }
            (t, out)
        })
        .collect();
    let mut px = vec![0u8; n * n * 4];
    for (t, data) in tiles {
        let (tx, tz) = (t % (n / T) * T, t / (n / T) * T);
        for z in 0..T {
            let a = ((tz + z) * n + tx) * 4;
            px[a..a + T * 4].copy_from_slice(&data[z * T * 4..(z + 1) * T * 4]);
        }
    }
    px
}
