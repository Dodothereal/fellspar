use super::*;
use crate::inventory::Inventory;
use crate::item::drops;

const STATIONS: &[Station] = &[Station::Hand, Station::Bench, Station::Loom, Station::Anvil];

fn recipe(out: ItemId) -> &'static Recipe {
    RECIPES.iter().find(|r| r.out.id == out).unwrap()
}

#[test]
fn house_blocks_are_placeable_in_shape_and_craftable_in_wander() {
    use crate::item::{Use, catalogue, item};
    let catalogue = catalogue();
    let mut blocks: Vec<_> = (id::LIME_PLASTER..=id::BOOKSHELF).collect();
    for base in [id::CLAY_ROOF, id::SLATE_SHINGLE, id::RIVER_PAVING, id::PARQUET] {
        for variant in [reg().slab_of(base).unwrap(), reg().stair_of(base).unwrap()] {
            assert_eq!(reg().def(variant).base, base);
            assert_eq!(recipe(variant).needs[0].any, [base]);
            blocks.push(variant);
        }
    }
    let sickle = Stack::new(it::FLINT_SICKLE, 1);
    for block in blocks {
        let d = item(block);
        assert!(catalogue.contains(&block), "{}", d.name);
        assert_eq!(d.does, Use::Place(block));
        let mut pack = Inventory::default();
        let r = recipe(block);
        assert_eq!(r.at, Station::Bench);
        for need in &r.needs {
            pack.add(Stack::new(need.any[0], need.n));
        }
        assert_eq!(Crafting::new(&pack, &[Station::Bench]).status(r), CraftStatus::Ready);
        assert!(r.craft(&mut pack));
        assert_eq!(pack.count(block), r.out.n as u32);
        assert_eq!(drops(block, &sickle, || 0.0), [Stack::new(block, 1)]);
    }
    assert!(drops(id::LATTICE_GLASS, &Stack::EMPTY, || 0.0).is_empty());
}

#[test]
fn regional_masonry_and_textiles_spend_their_local_ingredients() {
    use Station::{Bench, Loom};
    assert_eq!(smelt(id::PUMICE), smelt(id::SAND));
    assert_eq!(smelt(id::SHALE), smelt(id::CLAY));
    let check = |station, out, quantity: u16, inputs: &[(ItemId, u16)]| {
        let r = recipe(out);
        let mut pack = Inventory::default();
        for &(id, n) in inputs {
            pack.add(Stack::new(id, n));
        }
        assert_eq!(Crafting::new(&pack, &[Station::Hand]).status(r), CraftStatus::Away);
        assert_eq!(Crafting::new(&pack, &[station]).status(r), CraftStatus::Ready);
        assert!(r.craft(&mut pack));
        assert_eq!(pack.count(out), quantity as u32);
        assert!(inputs.iter().all(|&(i, _)| pack.count(i) == 0));
    };
    check(Bench, id::ROSE_BRICK, 4, &[(id::ROSESTONE, 2), (id::JASPER, 2)]);
    check(Bench, id::AZURE_TILE, 4, &[(id::OCHRE_BRICK, 4), (id::VERDIGRIS, 1)]);
    check(Bench, id::LIME_PLASTER, 4, &[(id::TRAVERTINE, 1), (id::SAND, 3)]);
    check(Bench, id::SUNBELL_MOSAIC, 4, &[(id::LIME_PLASTER, 4), (id::SUNBELL, 1), (id::STARFLOWER, 1)]);
    check(Loom, id::FELT_WHITE, 2, &[(id::COTTON_GRASS, 3), (it::FIBRE, 1)]);
    check(Loom, id::FELT_RED, 4, &[(id::FELT_WHITE, 4), (id::FIREWEED, 1)]);
    check(Loom, id::FELT_INDIGO, 4, &[(id::FELT_WHITE, 4), (id::HEATHER, 1)]);
    check(Loom, id::FELT_MOSS, 4, &[(id::FELT_WHITE, 4), (id::AGAVE, 1)]);
}

#[test]
fn two_logs_three_reeds_and_scree_bootstrap_the_first_pick() {
    let mut pack = Inventory::default();
    for (b, n) in [(id::LANTERN_LOG, 2), (id::REED, 3), (id::SCREE, 3)] {
        for _ in 0..n {
            for stack in drops(b, &Stack::EMPTY, || 0.0) {
                assert_eq!(pack.add(stack), 0);
            }
        }
    }
    for out in [id::LANTERN_PLANK, id::LANTERN_PLANK, it::HAFT, it::CORD, id::WORKBENCH] {
        let r = recipe(out);
        assert_eq!(Crafting::new(&pack, &[Station::Hand]).status(r), CraftStatus::Ready);
        assert!(r.craft(&mut pack));
    }
    let pick = recipe(it::FLINT_PICK);
    let away = Crafting::new(&pack, &[Station::Hand]);
    assert_eq!(away.status(pick), CraftStatus::Away);
    assert_eq!(away.batch_size(pick, 5), 0);
    assert_eq!(pack.remove(id::WORKBENCH, 1), 1);
    assert_eq!(Crafting::new(&pack, &[Station::Hand, Station::Bench]).batch_size(pick, 5), 1);
    assert!(pick.craft(&mut pack));
    assert_eq!((pack.count(it::FLINT_PICK), pack.count(it::HAFT)), (1, 2));
    assert_eq!(pack.slots.iter().map(|s| s.n).sum::<u16>(), 3);
    assert_eq!(drops(id::COPPER_SEAM, &pick.out, || 0.0), [Stack::new(it::RAW_COPPER, 1)]);
}

#[test]
fn full_pack_can_spend_a_smaller_pile_or_an_alternative() {
    let mut pack = Inventory::default();
    pack.slots.fill(Stack::new(id::LOAM, 99));
    pack.slots[2] = Stack::new(id::LANTERN_LOG, 1);
    pack.slots[30] = Stack::new(id::LANTERN_LOG, 4);
    let r = recipe(id::LANTERN_PLANK);
    assert_eq!(Crafting::new(&pack, STATIONS).status(r), CraftStatus::Ready);
    assert!(r.craft(&mut pack));
    assert_eq!(pack.slots[2], r.out);
    assert_eq!(pack.slots[30].n, 4);

    pack.slots[2] = Stack::new(id::LANTERN_PLANK, 10);
    pack.slots[30] = Stack::new(id::DUSK_PLANK, 2);
    let bench = recipe(id::WORKBENCH);
    let view = Crafting::new(&pack, STATIONS);
    let mut ingredients = Vec::new();
    view.ingredients(bench, |line, s, missing| ingredients.push((line, s, missing)));
    assert_eq!(ingredients, [
        (0, Stack::new(id::DUSK_PLANK, 2), false),
        (0, Stack::new(id::LANTERN_PLANK, 4), false),
    ]);
    assert_eq!(view.batch_size(bench, 5), 2);
    assert!(bench.craft(&mut pack));
    assert_eq!(pack.slots[2], Stack::new(id::LANTERN_PLANK, 6));
    assert_eq!(pack.slots[30], bench.out);
    assert!(bench.craft(&mut pack));
    assert_eq!(pack.slots[2], Stack::EMPTY);
    assert_eq!(pack.slots[30], Stack::new(id::WORKBENCH, 2));
}

#[test]
fn freeing_a_slot_uses_the_fewest_substitutions() {
    let anvil = recipe(id::ANVIL);
    let mut pack = Inventory::default();
    pack.slots.fill(Stack::new(id::LOAM, 99));
    pack.slots[2] = Stack::new(it::COPPER_BAR, 12);
    pack.slots[10] = Stack::new(it::IRON_BAR, 2);
    pack.slots[11] = Stack::new(it::IRON_BAR, 6);
    pack.slots[12] = Stack::new(id::FELL_BRICK, 7);
    let mut with_spare = pack.clone();
    with_spare.slots[1] = Stack::new(id::FELL_BRICK, 1);
    assert!(anvil.craft(&mut with_spare));
    assert_eq!(with_spare.slots[1], anvil.out);
    assert_eq!((with_spare.count(it::COPPER_BAR), with_spare.count(it::IRON_BAR)), (4, 8));
    assert!(anvil.craft(&mut pack));
    assert_eq!(pack.slots[10], anvil.out);
    assert_eq!((pack.count(it::COPPER_BAR), pack.count(it::IRON_BAR)), (6, 6));
}

#[test]
fn partial_output_is_atomic_and_wear_sensitive() {
    let mut pack = Inventory::with_size(3);
    pack.slots[0] = Stack::new(id::LANTERN_LOG, 15);
    pack.slots[1] = Stack::new(id::LANTERN_PLANK, 97);
    pack.slots[2] = Stack { wear: 1, ..Stack::new(id::LANTERN_PLANK, 92) };
    let r = recipe(id::LANTERN_PLANK);
    let before = pack.clone();
    let view = Crafting::new(&pack, STATIONS);
    assert!(r.craftable(&pack));
    assert_eq!(view.count(id::LANTERN_PLANK), 189);
    assert_eq!(view.status(r), CraftStatus::Full);
    assert_eq!(view.batch_size(r, 5), 0);
    assert!(!r.craft(&mut pack));
    assert_eq!(pack, before);
    pack.slots[2].wear = 0;
    assert_eq!(Crafting::new(&pack, STATIONS).batch_size(r, 5), 2);
    assert!(r.craft(&mut pack));
    assert_eq!((pack.slots[0].n, pack.slots[1].n, pack.slots[2].n), (14, 99, 94));
}

#[test]
fn repeated_ingredient_ids_cannot_pay_twice() {
    let mut pack = Inventory::default();
    pack.add(Stack::new(it::FIBRE, 2));
    let before = pack.clone();
    let mut r = recipe(it::CORD).clone();
    r.needs[0].any.push(it::FIBRE);
    assert!(!r.craftable(&pack));
    assert!(!r.craft(&mut pack));
    r.needs = vec![Need { any: vec![it::FIBRE], n: 2 }, Need { any: vec![it::FIBRE], n: 1 }];
    assert_eq!(Crafting::new(&pack, STATIONS).status(&r), CraftStatus::Missing);
    assert!(!r.craft(&mut pack));
    assert_eq!(pack, before);
}

#[test]
fn every_book_preview_matches_repeated_transactions() {
    for r in RECIPES.iter() {
        assert!(r.out.n > 0 && r.out.n <= r.out.def().stack);
        for size in [0, 3, 40, 48] {
            for stock in [0, 1, 7, 99] {
                let mut pack = Inventory::with_size(size);
                for need in &r.needs {
                    for &id in &need.any {
                        pack.add(Stack::new(id, stock));
                    }
                }
                if size == 40 {
                    for s in pack.slots.iter_mut().filter(|s| s.is_empty()) {
                        *s = Stack::new(id::LOAM, 99);
                    }
                }
                let before = pack.clone();
                let view = Crafting::new(&pack, STATIONS);
                let status = view.status(r);
                let batches = view.batch_size(r, 5);
                let mut spent = pack.clone();
                let mut totals = vec![0; r.needs.len()];
                let mut short = false;
                view.ingredients(r, |line, stack, missing| {
                    assert!(r.needs[line].any.contains(&stack.id));
                    totals[line] += stack.n;
                    if missing {
                        short = true;
                    } else {
                        assert_eq!(spent.remove(stack.id, stack.n as u32), stack.n as u32);
                    }
                });
                assert!(r.needs.iter().zip(totals).all(|(need, n)| need.n == n));
                assert_eq!(short, status == CraftStatus::Missing);
                assert_eq!(pack, before);
                assert_eq!(status == CraftStatus::Missing, !r.craftable(&pack));
                let made = if r.craft(&mut pack) {
                    assert_eq!(spent.add(r.out), 0);
                    assert_eq!(spent, pack);
                    1 + (1..5).take_while(|_| r.craft(&mut pack)).count()
                } else {
                    0
                };
                assert_eq!(status == CraftStatus::Ready, made > 0, "{}", r.out.def().name);
                assert_eq!(batches, made, "{}", r.out.def().name);
                if made == 0 {
                    assert_eq!(pack, before);
                }
            }
        }
    }
}
