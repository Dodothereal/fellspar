//! Short, event-driven sounds. Decoded by the loading thread and shared by
//! live playback, offscreen captures and the WAV exporter.
use super::super::foley::fleet;
use fellspar_core::vehicle::VehicleKind;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum VehicleSound {
    Door,
    Canopy,
    Deploy,
    Crash,
    Horn,
    TruckHorn,
    Lock,
    Reload,
    Cannon,
    Rocket,
    Blast,
    Impact,
    Shift,
    Blowoff,
    Afterburn,
    Starter(VehicleKind),
}

impl VehicleSound {
    pub(in crate::audio) fn all() -> impl Iterator<Item = Self> {
        use VehicleSound::*;
        [
            Door, Canopy, Deploy, Crash, Horn, TruckHorn, Lock, Reload, Cannon, Rocket, Blast, Impact, Shift, Blowoff,
            Afterburn,
        ]
        .into_iter()
        .chain(VehicleKind::ALL.map(Starter))
    }

    fn key(self) -> &'static str {
        use VehicleSound::*;
        match self {
            Door => "door",
            Canopy => "canopy",
            Deploy => "deploy",
            Crash => "crash",
            Horn => "horn",
            TruckHorn => "truck-horn",
            Lock => "lock",
            Reload => "reload",
            Cannon => "cannon",
            Rocket => "rocket",
            Blast => "blast",
            Impact => "impact",
            Shift => "shift",
            Blowoff => "blowoff",
            Afterburn => "afterburn",
            Starter(VehicleKind::Roadster) => "ignition",
            Starter(VehicleKind::Rover) => "starter",
            Starter(VehicleKind::Falcon) => "spool",
            Starter(VehicleKind::Kestrel) => "rotor-start",
        }
    }

    pub(in crate::audio) fn takes(self) -> u32 {
        fleet::count(self.key()) as u32
    }

    pub(in crate::audio) fn spread(self) -> f32 {
        use VehicleSound::*;
        match self {
            Lock | Horn | TruckHorn => 0.0,
            Cannon | Rocket | Starter(_) => 0.026,
            _ => 0.049,
        }
    }

    pub(in crate::audio) fn render(self, take: u32, sr: f32) -> Vec<f32> {
        use VehicleSound::*;
        let mut x = fleet::samples(self.key(), (take % self.takes()) as usize, sr).expect("checked fleet recording");
        // Preserve the launch and detonation tails. Rapid guns must leave
        // space for the next round at up to ten rounds per second.
        let (trim, gain) = match self {
            Cannon => (0.32, 1.05),
            Impact => (0.31, 0.80),
            Blast => (3.40, 1.40),
            Rocket => (1.90, 1.22),
            Starter(_) => (2.20, 0.87),
            _ => (2.30, 1.0),
        };
        let n = x.len().min((trim * sr) as usize);
        // Blend the starter into the running motor as it reaches speed.
        let fade = match self {
            Starter(kind) if kind.aircraft() => 0.62,
            Starter(_) | Afterburn => 0.20,
            _ if n < x.len() => 0.064,
            _ => 0.012,
        };
        x.truncate(n);
        for (i, s) in x.iter_mut().enumerate() {
            let tail = ((n - 1 - i) as f32 / (fade * sr)).min(1.0);
            *s *= gain * tail * tail * (i as f32 / (0.0006 * sr)).min(1.0);
        }
        x
    }
}
