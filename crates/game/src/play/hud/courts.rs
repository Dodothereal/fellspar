//! Fight and trial information fits below the compass. Every timing cue
//! has a visual counterpart. In particular Songwell also works in silence.

use super::*;
use fellspar_core::{creature::vigil::Beat, sim::courts::Trial, worldgen::ruins::Ruin};

mod siege;

const MINT: Ink = Ink::rgb(0x9BFFD9);
const WARN: Ink = Ink::rgb(0xFF996A);

pub(super) fn status(ui: &mut Ui, gpu: &Gpu, sim: &Sim, top: f32) -> Option<f32> {
    let mid = ui.size.x * 0.5;
    if let Some(t) = &sim.trial {
        return Some(trial(ui, gpu, sim, t, mid, top));
    }
    // The siege clock keeps running for the whole duel. Once Kilnheart
    // has risen, give its health and dodge cues the entire slot.
    let Some(c) = sim.keeper() else {
        return sim.siege.as_ref().filter(|b| b.round < 4 || b.wait > 0)
            .map(|battle| siege::draw(ui, gpu, sim, battle, top));
    };
    let d = c.vigil.as_ref()?;
    let stats = c.kind.traits();
    let r = Rect::new(mid - 264.0, top, 528.0, 89.0);
    ui.rect(r, LINE.a(0.93));
    if let Some(action) = d.evade(sim.player.pos) {
        // Well below the sights, over the floor. The keeper's face and core
        // stay in view and the word sits by the marks it refers to.
        let centre = ui.size * vec2(0.5, 0.7);
        let width = ui.width(Face::Bold, 22.0, action) * 0.5 + 13.0;
        let key = Rect::new(centre.x - width, centre.y - 17.0, width * 2.0, 34.0);
        ui.rect(key.inset(-2.0), LINE);
        ui.rect(key, Ink::rgb(0x821F28));
        ui.text_mid(gpu, Face::Bold, 22.0, centre, IVORY, action);
        for sign in [-1.0, 1.0] {
            for i in 0..3 {
                let x = centre.x + sign * (width + 10.0 + 5.0 * i as f32);
                let h = 16.0 - 5.0 * i as f32;
                let dash = Rect::new(x - 2.5, centre.y - h * 0.5, 5.0, h);
                ui.rect(dash.inset(-1.5), LINE);
                ui.rect(dash, WARN);
            }
        }
    }
    let at = |y| vec2(mid, r.y + y);
    let frac = d.fraction(0.0);
    let (text, color) = match d.beat {
        Beat::Stalk if d.fury() > 0.0 => ("Furious   /   Guard up", WARN),
        Beat::Stalk => ("Guard up   /   Watch the ground", IVORY),
        Beat::Tell => (d.attack.warning(), AMBER),
        Beat::Strike => (d.attack.warning(), WARN),
        Beat::Recover => ("Guard down   /   Strike for 35% extra damage", MINT),
    };
    if let Some(icon) = c.kind.crest() {
        ui.emblem(icon, Rect::new(r.x + 15.0, r.y + 4.0, 29.0, 29.0));
    }
    let rank = if d.encore { "Encore" } else if c.kind == Kind::Moonwake { "Finale" }
        else if c.kind.sovereign() { "Boss" } else { "Miniboss" };
    ui.text(gpu, Face::Bold, 18.0, vec2(r.x + 52.0, r.y + 10.0), AMBER, rank);
    ui.text_mid(gpu, Face::Display, 25.0, at(18.0), IVORY, stats.name);
    let hp = format!("{:.0} / {:.0}", c.health.ceil(), stats.health);
    ui.text_right(gpu, Face::Bold, 18.0, vec2(r.x + r.w - 17.0, r.y + 10.0), IVORY, &hp);
    let track = Rect::new(r.x + 15.0, r.y + 37.0, r.w - 30.0, 13.0);
    bar(ui, track, c.health / stats.health, RED.mix(IVORY, (c.hurt - 0.25).max(0.0) * 2.0));
    for n in 1..10 {
        let w = if n == 5 { 4.0 } else { 2.0 };
        ui.rect(Rect::new(track.x + track.w * n as f32 * 0.1 - w * 0.5, track.y, w, track.h), LINE.a(0.8));
    }
    ui.text_mid(gpu, Face::Bold, 20.0, at(66.0), color, text);
    if d.beat != Beat::Stalk {
        let k = if d.beat == Beat::Tell { frac } else { 1.0 - frac };
        ui.rect(Rect::new(mid - track.w * k * 0.5, r.y + 83.0, track.w * k, 3.0), color);
    }
    Some(top + r.h + 12.0)
}

fn trial(ui: &mut Ui, gpu: &Gpu, sim: &Sim, t: &Trial, mid: f32, top: f32) -> f32 {
    let kind = t.site.kind;
    let r = Rect::new(mid - 230.0, top, 460.0, 72.0);
    ui.rect(r, LINE.a(0.93));
    let a = vec2(r.x + 15.0, r.y + 10.0);
    ui.text(gpu, Face::Display, 22.0, a, AMBER, kind.name());
    let line = |ui: &mut Ui, text: &str| {
        ui.text(gpu, Face::Bold, 19.0, a + Vec2::Y * 31.0, IVORY, text);
    };
    match kind {
        Ruin::Songwell => {
            let count = t.notes().len();
            if t.listening() {
                line(ui, &format!("Listen    /    {count} notes"));
            } else {
                line(ui, &format!("Your turn    /    {} of {count}", t.progress));
            }
            for (i, tint) in [0xFFBB35, 0x32E9FF, 0xFF529B, 0x85F34D].into_iter().enumerate() {
                let x = mid + 16.0 + i as f32 * 52.0;
                let lit = t.playing() == Some(i);
                let b = Rect::new(x, top + 13.0, 42.0, 46.0);
                if lit { ui.rect(b.inset(-3.0), IVORY); }
                ui.rect(b, Ink::rgb(tint).a(if lit { 1.0 } else { 0.18 }));
                let width = i as f32 * 8.0;
                for n in 0..=i {
                    let hint = Rect::new(x + 18.5 - width * 0.5 + n as f32 * 8.0, b.y + 10.0, 5.0, 26.0);
                    ui.rect(hint, if lit { LINE } else { Ink::rgb(tint) });
                }
            }
        }
        Ruin::LanternAscent => {
            let delta = t.next_lamp().map_or(0, |p| p.1 - sim.player.pos.y.floor() as i32);
            line(ui, &format!("{} / 6 lit    /    Next lamp {delta:+} m", t.progress));
            ui.text_right(gpu, Face::Bold, 24.0, vec2(mid + 213.0, top + 23.0), MINT, &format!("{:.2} s", t.ticks as f32 * 0.05));
        }
        _ => {
            line(ui, &format!("{} / 9 lit    /    {} moves", t.lights.count_ones(), t.progress));
            for i in 0..9 {
                let ink = if t.lights & (1 << i) == 0 { Ink::rgb(0x60718B) } else { AMBER };
                ui.rect(Rect::new(mid + 160.0 + (i % 3) as f32 * 18.0, top + 11.0 + (i / 3) as f32 * 18.0, 14.0, 14.0), ink);
            }
        }
    }
    top + r.h + 12.0
}
