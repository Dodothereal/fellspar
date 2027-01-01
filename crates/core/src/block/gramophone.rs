//! A wind-up player in eighths of one block. The unturned horn opens
//! towards +Z, the winding key sits on +X and the crook rises at the back.

use super::{Cuboid, Cuboids, FACING_FACE, Parts, rot};
use crate::tex::Tex;
use std::sync::LazyLock;

pub(super) fn model(meta: u16) -> Cuboids {
    static TURNS: LazyLock<[[Cuboid; 18]; 4]> = LazyLock::new(|| std::array::from_fn(turn));
    Cuboids(Parts::Fixed(&TURNS[(meta & 3) as usize]))
}

fn turn(facing: usize) -> [Cuboid; 18] {
    use Tex::*;
    let piece = |a, b, t: Tex| {
        let (min, max) = rot(a, b, facing as u16);
        Cuboid {
            min,
            max,
            tex: [t as u16; 6],
        }
    };
    let front = FACING_FACE[facing];
    let mut cabinet = piece([1, 0, 0], [7, 2, 8], GramophoneCase);
    cabinet.tex[front] = GramophoneFront as u16;
    cabinet.tex[2] = GramophoneDeck as u16;

    // Top-face UVs are in world XZ. Turn the off-centre record with the
    // geometry so the three sections always share one set of grooves.
    let disc = [
        GramophoneDisc,
        GramophoneDiscEast,
        GramophoneDiscNorth,
        GramophoneDiscWest,
    ][facing];
    let vinyl = |a, b| {
        let mut c = piece(a, b, GramophoneEdge);
        c.tex[2] = disc as u16;
        c
    };
    let flare = |a, b| {
        let mut c = piece(a, b, GramophoneFlute);
        c.tex[front] = GramophoneMouth as u16;
        c
    };

    [
        cabinet,
        // Chamfered platter, with its label towards the front of the deck.
        vinyl([1, 2, 4], [2, 3, 7]),
        vinyl([2, 2, 3], [5, 3, 8]),
        vinyl([5, 2, 4], [6, 3, 7]),
        // Winding crank and ebony knob.
        piece([7, 1, 5], [8, 3, 6], GramophoneBrass),
        piece([7, 2, 2], [8, 3, 5], GramophoneBrass),
        piece([7, 3, 2], [8, 4, 3], GramophoneGrip),
        // Pivot, swept arm and pickup touching the last groove.
        piece([6, 2, 4], [7, 4, 5], GramophoneBrass),
        piece([6, 3, 5], [7, 4, 7], GramophoneArm),
        piece([5, 3, 6], [6, 4, 7], GramophonePickup),
        // The narrow pipe turns twice before the bell. Four separate
        // rolled petals make a recessed opening with clipped corners.
        piece([1, 2, 0], [2, 5, 1], GramophoneBrass),
        piece([1, 5, 0], [5, 6, 1], GramophoneBrass),
        piece([3, 4, 1], [5, 7, 2], GramophoneBrass),
        flare([2, 4, 2], [6, 7, 3]),
        flare([1, 4, 2], [2, 7, 4]),
        flare([6, 4, 2], [7, 7, 4]),
        flare([2, 7, 2], [6, 8, 3]),
        flare([2, 3, 2], [6, 4, 3]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{FACE_DIR, cuboids, id, reg, with_meta};
    use crate::item::{Stack, Use, catalogue, drops, item};
    use crate::physics::{raycast, tests::stage};
    use glam::DVec3;

    #[test]
    fn shape_and_wander_share_the_collectible() {
        let b = id::GRAMOPHONE;
        assert_eq!(b, id::KILN_CREST + 1);
        assert_eq!(b, 254);
        assert_eq!(reg().def(b).key, "gramophone");
        assert!(reg().def(b).faces_player && reg().def(b).needs_floor);
        assert!(catalogue().contains(&b));
        assert_eq!(item(b).does, Use::Place(b));
        for m in 0..4 {
            assert_eq!(
                drops(with_meta(b, m), &Stack::EMPTY, || 0.5),
                [Stack::new(b, 1)]
            );
        }
    }

    #[test]
    fn cabinet_and_flare_turn_together_and_present_a_pickable_mouth() {
        let mut world = stage(0);
        let base = cuboids(id::GRAMOPHONE, 0);
        for (m, front) in FACING_FACE.into_iter().enumerate() {
            let state = with_meta(id::GRAMOPHONE, m as u16);
            let parts = cuboids(state, 0);
            let shapes = parts.as_slice();
            assert_eq!(shapes.len(), base.as_slice().len());
            assert_eq!(shapes[0].tex[front], Tex::GramophoneFront as u16);
            assert!(
                shapes
                    .iter()
                    .any(|c| c.tex[front] == Tex::GramophoneMouth as u16)
            );
            for (i, (a, c)) in base.as_slice().iter().zip(shapes).enumerate() {
                assert_eq!((c.min, c.max), rot(a.min, a.max, m as u16));
                for other in &shapes[..i] {
                    assert!(
                        (0..3)
                            .any(|axis| c.min[axis] >= other.max[axis]
                                || other.min[axis] >= c.max[axis]),
                        "overlap between {c:?} and {other:?}"
                    );
                }
            }

            world.set(8, 0, 8, state);
            let dir = DVec3::from_array(FACE_DIR[front].map(f64::from));
            let eye = DVec3::new(8.5, 5.5 / 8.0, 8.5) + 2.0 * dir;
            let hit = raycast(&world, eye, -dir, 3.0, false).unwrap();
            assert_eq!((hit.block, hit.face), ([8, 0, 8], front));
            assert!((hit.distance - 2.125).abs() < 1e-6);
        }
    }
}
