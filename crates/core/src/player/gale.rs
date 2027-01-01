use super::{Intent, Mode, Player};
use crate::item::{Slot, Stack, it};
use crate::physics::tests::stage;
use crate::save::Vault;
use crate::sim::Sim;
use crate::world::World;
use glam::DVec3;
use std::fs;

const DT: f64 = 1.0 / 120.0;

fn jump(p: &mut Player, w: &World) {
    p.travel(
        w,
        Intent {
            jump: true,
            ..Intent::default()
        },
        DT,
    );
}

fn take_off(p: &mut Player, w: &World) {
    jump(p, w);
    assert!(p.vel.y > 8.0);
    for _ in 0..40 {
        p.travel(w, Intent::default(), DT);
    }
    assert!(!p.contact.floor && p.vel.y < 0.0);
}

fn airborne() -> Sim {
    let w = stage(0);
    let mut p = Player::new(DVec3::new(5.5, 0.0, 5.5), Mode::Wander);
    p.gear[Slot::Boots as usize] = Stack::new(it::GALE_BOOTS, 1);
    take_off(&mut p, &w);
    Sim::new(w, p)
}

fn checkpoint(mut sim: Sim) -> Sim {
    let dir = std::env::temp_dir().join(format!("fellspar-gale-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let vault = Vault::open(&dir).unwrap();
    vault.save("Gale", 1, &mut sim).unwrap();
    let mut restored = Vault::restore(Vault::header(&dir).unwrap());
    drop(vault);
    fs::remove_dir_all(dir).unwrap();
    // Supply the same flat terrain immediately, isolating reload from streaming.
    restored.world = sim.world;
    restored
}

#[test]
fn midair_checkpoints_preserve_one_gust_until_landing() {
    let mut s = checkpoint(airborne());
    jump(&mut s.player, &s.world);
    assert!(s.player.vel.y > 8.0, "lost an unused gust");
    s.player.gear[Slot::Coat as usize] = Stack::new(it::STAR_MANTLE, 1);
    for _ in 0..3 {
        let height = s.player.pos.y;
        s = checkpoint(s);
        assert!(s.player.gale_boots() && !s.player.gliding());
        s.player.travel(&s.world, Intent::default(), DT);
        jump(&mut s.player, &s.world);
        assert!(
            s.player.pos.y < height && s.player.vel.y < 0.0,
            "reload restored a spent gust"
        );
        assert!(s.player.gliding());
    }
    for _ in 0..120 {
        s.player.travel(&s.world, Intent::default(), DT);
        if s.player.contact.floor {
            break;
        }
    }
    assert!(s.player.contact.floor);
    assert!(!s.player.gale_spent, "still spent on the landing tick");
    take_off(&mut s.player, &s.world);
    jump(&mut s.player, &s.world);
    assert!(s.player.vel.y > 8.0, "landing did not restore the gust");
}

#[test]
fn older_players_without_a_spent_flag_still_get_one_gust() {
    let s = airborne();
    let mut saved = serde_json::to_value(s.player).unwrap();
    saved.as_object_mut().unwrap().remove("gale_spent");
    let mut p: Player = serde_json::from_value(saved).unwrap();
    p.wake();
    jump(&mut p, &s.world);
    assert!(p.vel.y > 8.0);
    p.travel(&s.world, Intent::default(), DT);
    let rising = p.vel.y;
    jump(&mut p, &s.world);
    assert!(p.vel.y < rising);
}

#[test]
fn streaming_resets_gliding_without_recharging_the_boots() {
    let mut s = airborne();
    let p = &mut s.player;
    p.gear[Slot::Coat as usize] = Stack::new(it::STAR_MANTLE, 1);
    jump(p, &s.world);
    assert!(p.vel.y > 8.0);
    for _ in 0..40 {
        jump(p, &s.world);
    }
    assert!(p.gliding());
    let pos = p.pos;
    let loading = World::new(1);
    p.travel(&loading, Intent::default(), DT);
    assert_eq!(p.pos, pos);
    assert!(!p.gliding());
    jump(p, &s.world);
    assert!(
        p.gliding() && p.vel.y < 0.0,
        "streaming restored a spent gust"
    );
}
