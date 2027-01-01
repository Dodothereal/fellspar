//! Explosions use ordinary world edits. This keeps lighting, flowing water,
//! support, machines, resident loot and the save journal in agreement.
use super::{combat::Impact, *};
use crate::block::{State, id, id_of, reg};
use crate::noise::{mix, unit};

const DAMAGE_RADIUS: f64 = 10.5;

impl Sim {
    pub(super) fn impact(&mut self, shot: &Projectile, at: DVec3, victim: Impact) {
        let dir = shot.velocity.normalize_or_zero();
        let mut material = id::AIR;
        let mut removed = 0;
        let hit = if shot.rocket {
            // Demolition first. Remaining cover can still shield a creature.
            (removed, material) = self.crater(at + dir * 0.60);
            let living = self.blast_creatures(at - dir * 0.03, victim);
            let parked = self.fleet.blast_vehicles(at, victim, shot.owner);
            living || parked
        } else {
            match victim {
                Impact::Creature(i) => {
                    self.wound(i, 9.0, dir * 5.2, shot.pos);
                    true
                }
                Impact::Vehicle(_) => true,
                Impact::Terrain([x, y, z]) => {
                    material = self.world.get(x, y, z);
                    if material != id::AIR && (0.0..=3.0).contains(&reg().def(material).hardness) {
                        removed = self.remove_pair((x, y, z), material, false);
                    }
                    false
                }
            }
        };
        self.events.push(Event::Vehicle(Effect::Impact { at, rocket: shot.rocket, hit, removed, material }));
    }

    /// The inner core cuts through heavy construction. The rough outer lip
    /// reaches farther into earth and timber. Only touch loaded terrain.
    fn crater(&mut self, origin: DVec3) -> (u16, State) {
        let block = origin.floor().as_ivec3();
        let r = reg();
        let mut material = id::AIR;
        let mut nearest = f64::INFINITY;
        let mut count = 0;
        // Top down, so a newly opened shaft admits skylight immediately.
        for y in (block.y - 8..=block.y + 8).rev() {
            for z in block.z - 8..=block.z + 8 {
                for x in block.x - 8..=block.x + 8 {
                    let mut d = dvec3(x as f64, y as f64, z as f64) + 0.5 - origin;
                    if d.y < 0.0 {
                        d.y *= 1.17;
                    }
                    let square = d.length_squared();
                    if square > 8.0 * 8.0 || !self.world.ready(x, z) {
                        continue;
                    }
                    let s = self.world.get(x, y, z);
                    if id_of(s) == id::AIR {
                        continue;
                    }
                    let hardness = r.def(s).hardness;
                    if hardness < 0.0 {
                        continue;
                    } // Underbone and liquids.
                    let rough = unit(mix(x, y, z, self.tick as u32)) as f64 - 0.5;
                    let radius = 7.50 - 0.53 * hardness.min(8.0) as f64 + rough;
                    if square > radius * radius {
                        continue;
                    }
                    let removed = self.remove_pair((x, y, z), s, false);
                    if removed == 0 {
                        continue;
                    }
                    if square < nearest {
                        nearest = square;
                        material = s;
                    }
                    count += removed;
                }
            }
        }
        (count, material)
    }

    fn blast_creatures(&mut self, at: DVec3, direct: Impact) -> bool {
        let mut hit = false;
        // Treat every contact as simultaneous. Reap only after the last
        // hit so death effects and drops cannot change any target index.
        let mut killed = false;
        for i in 0..self.creatures.len() {
            let c = &self.creatures[i];
            if c.dead || !c.kind.is_living() {
                continue;
            }
            let centre = c.pos + DVec3::Y * c.kind.traits().body.height * 0.5;
            let d = centre - at;
            let range = d.length();
            let strength = if matches!(direct, Impact::Creature(index) if index == i) {
                1.0
            } else {
                if range >= DAMAGE_RADIUS || physics::solid_ray(&self.world, at, d, range).is_some() {
                    continue;
                }
                1.0 - range / DAMAGE_RADIUS
            };
            let push = (d.normalize_or_zero() * 18.0 + DVec3::Y * 7.0) * strength;
            // A simultaneous cannon burst must not absorb a rocket strike.
            self.creatures[i].hurt = 0.0;
            killed |= self.apply_wound(i, (86.0 * strength) as f32, push, at);
            hit = true;
        }
        if killed { self.reap(); }
        hit
    }
}

impl Fleet {
    fn blast_vehicles(&mut self, at: DVec3, victim: Impact, owner: u64) -> bool {
        let occupied = self.current().map(|v| v.serial);
        let before = self.vehicles.len();
        self.vehicles.retain(|v| {
            if v.serial == owner || Some(v.serial) == occupied {
                return true;
            }
            let direct = matches!(victim, Impact::Vehicle(serial) if serial == v.serial);
            let centre = v.at.pos + DVec3::Y * (v.kind.size().y * 0.5);
            !direct && at.distance_squared(centre) > 4.0 * 4.0
        });
        self.seat = occupied.and_then(|id| self.vehicles.iter().position(|v| v.serial == id));
        before != self.vehicles.len()
    }
}
