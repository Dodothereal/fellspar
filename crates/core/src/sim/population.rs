//! Populate streamed habitat around the traveller. Nearby searches are always
//! peaceful. Hunters keep their own, slower opportunities beyond sight range.

use super::*;
use crate::creature::who_lives_here;
use crate::mesh::fluid_in;
use crate::worldgen::surface::Biome;

const NEAR: f64 = 36.0;
const HUNT_RANGE: f64 = 26.0;

#[derive(Clone, Copy)]
struct Spawn {
    kind: Kind,
    pos: DVec3,
}

fn visible_ahead(w: &World, eye: DVec3, look: DVec3, centre: DVec3) -> bool {
    let d = centre - eye;
    d.length_squared() < NEAR * NEAR && d.normalize_or_zero().dot(look) > 0.80 && physics::player_sight(w, eye, centre)
}

impl Sim {
    pub(super) fn populate(&mut self) {
        let me = self.player.pos;
        if self.landing || self.check_landing || self.player.dead || !self.world.ready(me.x.floor() as i32, me.z.floor() as i32) {
            return;
        }

        // A denser wildlife setting shouldn't make the night harder. Reserve
        // the original Wander allowance, including bosses raised with a core.
        let bosses = self.creatures.iter().filter(|c| c.kind == Kind::Colossus && !c.summoned).count();
        let foe_limit = (self.rules.crowd / 2).min(35);
        let limit = self.rules.crowd.saturating_sub(foe_limit.max(bosses));
        let mut hunters = foe_limit.saturating_sub(bosses);
        let mut wildlife = limit;
        let mut near = 0;
        let mut ahead = false;
        let look = self.player.look();
        let eye = self.player.eye();
        self.creatures.retain(|c| {
            if !c.kind.is_living() || c.kind == Kind::Colossus || c.vigil.is_some() || c.raider { return true; }
            let d2 = c.pos.distance_squared(me);
            if d2 >= 136.0 * 136.0 { return false; }
            if c.summoned { return true; }
            // Also honour a lowered crowd setting on the next survey.
            let t = c.kind.traits();
            let left = if t.hostile { &mut hunters } else { &mut wildlife };
            if *left == 0 { return false; }
            *left -= 1;
            if !t.hostile && d2 < NEAR * NEAR {
                near += 1;
                let centre = c.pos + DVec3::Y * t.body.height * 0.65;
                ahead = ahead || visible_ahead(&self.world, eye, look, centre);
            }
            true
        });
        if self.player.mode == Mode::Shape { hunters = 0; }

        let target = (limit / 3).clamp(4, 18).min(limit);
        // Coming over a ridge, all the nearby animals can be out of view
        // behind us. Leave space for a small group farther along the trail.
        let short = target.saturating_sub(near).max(if ahead { 0 } else { 2.min(limit - near) });
        if wildlife < short {
            self.creatures.retain(|c| {
                let d = c.pos - me;
                if wildlife < short && !c.summoned && c.kind.is_living() && !c.kind.traits().hostile
                    && d.length_squared() > 44.0 * 44.0 && d.dot(look) < 0.0
                {
                    wildlife += 1;
                    return false;
                }
                true
            });
        }

        // Hash each survey independently of weather, growth and drops.
        let seed = mix(me.x.floor() as i32, self.tick as i32, me.z.floor() as i32, self.world.generator.seed);
        if short > 0 && wildlife > 0 {
            self.nearby(seed, short.min(wildlife), near == 0, near >= target);
        }
        // Keep the remaining local slots free if our first survey failed.
        wildlife = wildlife.saturating_sub(short);
        if self.tick.is_multiple_of(10) {
            self.roaming(seed, wildlife, hunters);
        }
    }

    fn roaming(&mut self, seed: u32, mut wildlife: usize, mut hunters: usize) {
        let me = self.player.pos;
        for i in 0..3 {
            if wildlife == 0 && hunters == 0 { break; }
            let h = mix(i, 1, 0, seed);
            let d = 28.0 + unit(h.rotate_left(16)) as f64 * 80.0;
            let (dx, dz) = (unit(h) as f64 * std::f64::consts::TAU).sin_cos();
            let x = (me.x + dx * d).floor() as i32;
            let z = (me.z + dz * d).floor() as i32;
            // Keep looking for chambers near the player's depth, even under
            // a canopy, an overhang or a high floating island.
            let y = if h & 1 == 0 { Y_MAX } else { me.y.floor() as i32 + (h >> 1 & 31) as i32 - 16 };
            let roll = mix(x, i, z, seed);
            let peaceful = hunters == 0;
            let Some(start) = self.habitat(x, y, z, roll, peaceful) else { continue };
            let left = if start.kind.traits().hostile { &mut hunters } else { &mut wildlife };
            *left -= self.flock(start, roll, *left, HUNT_RANGE, peaceful);
        }
    }

    /// The first groups should be visible when control passes to the player.
    /// Later arrivals have more space and approach from farther away.
    fn nearby(&mut self, seed: u32, mut left: usize, empty: bool, forward_only: bool) {
        let me = self.player.pos;
        let eye = self.player.eye();
        let look = self.player.look();
        let (tries, max_groups) = if empty { (32, 3) } else { (12, 1) };
        let mut groups = 0;
        let minimum = if self.tick == 1 { 10.0 } else { 20.0 };
        for i in 0..tries {
            if left == 0 || groups == max_groups { break; }
            let h = mix(i, 0, 0, seed);
            let forward = forward_only || if empty { groups < 2 && i < 20 } else { i < 7 };
            // A narrow sample every few tries also catches viaducts.
            let spread = if !forward { std::f64::consts::TAU } else if i % 4 == 2 { 0.12 } else { 1.15 };
            let (dx, dz) = (self.player.yaw as f64 + (unit(h) as f64 - 0.5) * spread).sin_cos();
            let stagger = if self.tick == 1 && groups == 1 { 7.0 } else { 0.0 };
            let d = minimum + 2.0 + stagger + unit(h.rotate_left(16)) as f64 * 9.0;
            let x = (me.x + dx * d).floor() as i32;
            let z = (me.z - dz * d).floor() as i32;
            let roll = mix(x, i, z, seed);
            let Some(start) = self.habitat(x, me.y.floor() as i32 + 10, z, roll, true) else { continue };
            if start.pos.distance_squared(me) >= NEAR * NEAR { continue; }
            let centre = start.pos + DVec3::Y * start.kind.traits().body.height * 0.65;
            // Only the forward slots promise a sighting. The wider search
            // can still stock the water beside a player on the bank.
            if forward {
                if !visible_ahead(&self.world, eye, look, centre) { continue; }
            } else if !physics::sight(&self.world, eye, centre) { continue; }
            // Spread out family groups and favour a mix where the biome allows it.
            if self.creatures.iter().any(|c| c.kind.is_living() && (c.pos.distance_squared(start.pos) < 7.0 * 7.0
                || (i < 9 && c.kind == start.kind && c.pos.distance_squared(me) < NEAR * NEAR)))
            {
                continue;
            }
            let count = self.flock(start, roll, left, minimum, true);
            left -= count;
            groups += usize::from(count > 0);
        }
    }

    fn flock(&mut self, start: Spawn, roll: u32, left: usize, minimum: f64, peaceful: bool) -> usize {
        let n = roll >> 8;
        let size = match start.kind {
            Kind::Tuftling | Kind::Glimmerfin => 3 + n % 3,
            Kind::Cinderhound => 2 + n % 3,
            Kind::Bramblehart | Kind::Mossback | Kind::Stiltstrider | Kind::Sailwing | Kind::Lanternmoth => 2 + n % 2,
            Kind::Ribbonray => 1 + n % 2,
            Kind::Frostfox if n.is_multiple_of(4) => 2,
            _ => 1,
        };
        let mut count = 0;
        let base = start.pos.floor().as_ivec3();
        for j in 0..size * 3 {
            if count == left.min(size as usize) { break; }
            let p = if j == 0 {
                start.pos
            } else {
                let h = mix(base.x, j as i32, base.z, roll);
                // On narrow banks or bridges, also try following the strip
                // of habitat along either axis before giving up on a pair.
                let (dx, dz) = match (count, j) {
                    (1, 4) => (0, if h & 1 == 0 { 3 } else { -3 }),
                    (1, 5) => (if h & 1 == 0 { 3 } else { -3 }, 0),
                    _ => ((h % 9) as i32 - 4, ((h >> 8) % 9) as i32 - 4),
                };
                let (x, z) = (base.x + dx, base.z + dz);
                // Recheck the habitat, height and lighting of *each* member.
                let Some(other) = self.habitat(x, base.y + 3, z, roll, peaceful) else { continue };
                if other.kind != start.kind || (other.pos.y - start.pos.y).abs() > 2.0 { continue; }
                other.pos
            };
            if (p - self.player.pos).with_y(0.0).length_squared() < minimum * minimum
                || self.creatures.iter().any(|c| c.kind.is_living() && c.pos.distance_squared(p) < 2.0 * 2.0)
            {
                continue;
            }
            self.creatures.push(Creature::new(start.kind, p, birth_seed(p, self.tick)));
            count += 1;
        }
        count
    }

    fn habitat(&self, x: i32, from: i32, z: i32, roll: u32, peaceful: bool) -> Option<Spawn> {
        let w = &self.world;
        if !w.ready(x, z) { return None; }
        let top = w.sky_at(x, z);
        // Sailwings ride the thermals over the lava channels. No other
        // species uses molten rock for footing, even on a pack's fringes.
        if self.dimension() == Dimension::Cinder && top <= from && id_of(w.get(x, top - 1, z)) == id::EMBERFLOW && roll & 1 == 0 {
            let y = top as f64 + 12.0 + unit(roll) as f64 * 5.0;
            return self.clear_spawn(Kind::Sailwing, DVec3::new(x as f64 + 0.5, y, z as f64 + 0.5));
        }
        let y = self.footing(x, from.min(top).min(Y_MAX - 2), z)?;
        let water = fluid_in(w.get(x, y, z)) == Some(id::WATER);
        let floor = id_of(w.get(x, y - 1, z));
        let l = w.light_at(x, y, z);
        let glow = (l >> 4 & 15).max(l >> 8 & 15).max(l >> 12);
        let sky = l & 15;
        let b = w.biome_at(x, z);
        let night = self.night();
        let kind = match self.dimension() {
            Dimension::Cinder if water => return None,
            // Over open sea the whole local budget can otherwise go to
            // schools below the waves. A flock can ride the same stretch
            // of coast, but never spawn inside a pool, cave or ice sheet.
            Dimension::Surface if water && b.is_water() && y + 1 == SEA && top == SEA
                && sky >= 12 && roll.is_multiple_of(5) => Kind::Sailwing,
            _ if water => who_lives_here(b, y, sky, glow, night, true, roll)?,
            // Flyers can cross the two realms' viaducts without crowding the paths.
            Dimension::Cinder if matches!(floor, id::BASALT_BRICK | id::FELL_CARVED) => {
                if roll & 1 == 0 { Kind::Lanternmoth } else { Kind::Sailwing }
            }
            Dimension::Aether if matches!(floor, id::DUSK_PLANK | id::LANTERN_PLANK) => Kind::Sailwing,
            // Only undressed ground, ice and seams. No roofs, logs or machinery.
            _ if !matches!(floor, id::FELLSTONE..=id::MARBLE | id::CINDERROCK..=id::GLOWMOSS | id::HEATHER_SWARD..=id::JASPER) => return None,
            Dimension::Surface if peaceful && (sky < 4 || (night && roll.is_multiple_of(4))) => Kind::Lanternmoth,
            Dimension::Surface => who_lives_here(b, y, sky, glow, night && !peaceful, false, roll)?,
            Dimension::Cinder if !peaceful && glow <= 11 && roll % 8 < 5 => {
                if roll % 8 < 3 { Kind::Cinderhound } else { Kind::Shardback }
            }
            Dimension::Cinder if sky > 8 && roll.is_multiple_of(3) => Kind::Sailwing,
            Dimension::Cinder if b == Biome::Emberfall && sky > 5 && roll & 1 == 0 => Kind::Tuftling,
            Dimension::Cinder => Kind::Lanternmoth,
            Dimension::Aether if !peaceful && night && roll.is_multiple_of(3) => Kind::Gloam,
            Dimension::Aether if b.cold() => Kind::Frostfox,
            Dimension::Aether => match roll % 8 {
                0..=2 => Kind::Sailwing,
                3..=4 => Kind::Tuftling,
                5 if b == Biome::Duskwood => Kind::Bramblehart,
                _ => Kind::Lanternmoth,
            },
        };
        let lift = match kind {
            Kind::Sailwing => {
                // Water footing is the top liquid cell. On land it's the
                // air cell just above the ground.
                let surface = y + i32::from(water);
                if surface < top { return None; }
                (surface - y) as f64 + 4.0 + unit(roll) as f64 * 3.0
            }
            Kind::Lanternmoth => 1.1 + unit(roll) as f64 * 1.2,
            _ if water => -0.8,
            _ => 0.0,
        };
        self.clear_spawn(kind, DVec3::new(x as f64 + 0.5, y as f64 + lift, z as f64 + 0.5))
    }

    fn clear_spawn(&self, kind: Kind, pos: DVec3) -> Option<Spawn> {
        let w = &self.world;
        let body = kind.traits().body;
        let (lo, hi) = body.bounds(pos);
        if hi.y >= Y_MAX as f64 || body.stuck(w, pos) { return None; }
        // Large bodies can overlap a shoreline, lava edge or unlit column.
        for u in lo.x.floor() as i32..hi.x.ceil() as i32 {
            for v in lo.z.floor() as i32..hi.z.ceil() as i32 {
                if !w.ready(u, v) { return None; }
                if kind.traits().swims {
                    let y = pos.y.floor() as i32;
                    if !full_water(w.get(u, y, v)) || !full_water(w.get(u, y + 1, v)) { return None; }
                } else if (lo.y.floor() as i32..hi.y.ceil() as i32).any(|j| fluid_in(w.get(u, j, v)).is_some()) {
                    return None;
                }
            }
        }
        Some(Spawn { kind, pos })
    }
}

fn full_water(s: State) -> bool {
    s == id::WATER || crate::mesh::submerged(id_of(s))
}

#[test]
fn wild_swards_and_rocks_allow_spawns_but_new_building_blocks_do_not() {
    let mut sim = Sim::new(crate::physics::tests::stage(0), Player::new(DVec3::ZERO, Mode::Shape));
    for floor in (id::HEATHER_SWARD..=id::JASPER).chain([id::AZURE_TILE, id::ROSE_BRICK]) {
        sim.world.set(12, -1, 12, floor);
        assert_eq!(sim.habitat(12, 4, 12, 110, true).is_some(), floor <= id::JASPER, "floor {floor}");
    }
}

#[cfg(test)]
mod tests;
