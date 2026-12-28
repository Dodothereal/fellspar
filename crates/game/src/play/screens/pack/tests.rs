use super::*;
use fellspar_core::sim::Machine;

#[test]
fn hit_rectangles_fit_and_stay_disjoint() {
    fn contains(outer: Rect, inner: Rect) -> bool {
        outer.x <= inner.x && outer.y <= inner.y && outer.x + outer.w >= inner.x + inner.w && outer.y + outer.h >= inner.y + inner.h
    }
    fn check(panel: Rect, rects: &[Rect]) {
        for (i, &a) in rects.iter().enumerate() {
            assert!(contains(panel, a), "{a:?} outside {panel:?}");
            for b in &rects[..i] {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} overlaps {b:?}");
            }
        }
    }
    for size in [vec2(1280.0, 850.0), vec2(1511.0, 850.0), vec2(1350.0, 920.0), vec2(1920.0, 1080.0)] {
        let l = BagLayout::new(size);
        check(Rect::new(0.0, 0.0, size.x, size.y), &[l.book, l.panel]);
        assert!(l.book.y >= 48.0);
        let mut book = vec![l.search(false), l.affordable()];
        book.extend((0..layout::BOOK_COLS).map(|i| l.category(i)));
        book.extend((0..layout::BOOK_COLS * layout::BOOK_ROWS).map(|i| l.recipe(i)));
        check(l.book, &book);
        let mut right = vec![l.make(), l.make_five(), l.close(), l.output()];
        right.extend((0..9).map(|i| l.ingredient(i)));
        right.extend((0..3).map(|i| l.gear(i)));
        right.extend((0..BELT + PACK).map(|i| l.slot(i)));
        check(l.panel, &right);
        let l = BagLayout::machine(size);
        for coffer in [true, false] {
            let mut r = vec![l.close()];
            r.extend((0..BELT + PACK).map(|i| l.slot(i)));
            if coffer {
                r.extend((0..30).map(|i| l.coffer(i)));
            } else {
                r.extend((0..3).map(|i| l.kiln(i)));
            }
            check(l.panel, &r);
        }
    }
}

#[test]
fn search_accepts_words_and_limits_paste() {
    let mut bag = Bag { scroll: 222.0, pick: Some(12), ..Default::default() };
    for part in ["  Ember", " ", "Popp", "y"] {
        bag.edit_search(part, false);
    }
    assert_eq!(bag.search, "Ember Poppy");
    assert!(bag.search_focused);
    assert_eq!((bag.scroll, bag.pick), (0.0, None));
    bag.edit_search("", true);
    assert_eq!(bag.search, "Ember Popp");
    bag.edit_search(&"y".repeat(150), false);
    assert_eq!(bag.search.len(), 32);
    bag.clear_search();
    assert!(bag.search.is_empty() && !bag.search_focused);
}

/// Exercise the real frame and pointer path without menu or world-loading
/// dependencies. Optional PNGs go only to an explicitly supplied test folder.
#[test]
#[ignore = "requires a wgpu adapter"]
fn offscreen_pack_clicks() {
    use crate::play::game::Screen;
    use crate::play::settings::Settings;
    use crate::playtest::Tester;
    use winit::keyboard::KeyCode;
    let out = std::env::var_os("FELLSPAR_PACK_SHOTS").map(Into::into);
    let mut t = Tester::new(&std::env::temp_dir(), out, (1280, 850), Settings { zoom: 1.5, ..Default::default() });
    let p = &mut t.game.session.sim.player;
    p.mode = Mode::Wander;
    p.pack = Inventory::default();
    p.pack.slots[2] = Stack::new(id::LANTERN_LOG, 16);
    p.pack.slots[10] = Stack::new(it::COPPER_COAT, 1);
    t.game.screen = Screen::Satchel;
    t.frames(1);
    let l = BagLayout::new(t.game.ui.size);
    fn click(t: &mut Tester, rect: Rect, button: usize, shift: bool) {
        t.game.input.cursor = rect.mid() * t.game.ui.scale;
        t.game.input.key(KeyCode::ShiftLeft, shift);
        t.game.input.button(button, true);
        t.frames(1);
        t.game.input.button(button, false);
        t.game.input.key(KeyCode::ShiftLeft, false);
        t.frames(1);
    }
    click(&mut t, l.tab(Group::Building), 0, false);
    click(&mut t, l.recipe(0), 0, false);
    click(&mut t, l.make(), 0, false);
    click(&mut t, l.output(), 0, false);
    assert_eq!(t.game.session.sim.player.pack.count(id::LANTERN_PLANK), 8);
    click(&mut t, l.tab(Group::Home), 0, false);
    click(&mut t, l.recipe(0), 0, false);
    click(&mut t, l.make(), 0, false);
    assert_eq!(t.game.session.sim.player.pack.count(id::WORKBENCH), 1);
    // Both the diagram and the line of ingredients open the component.
    // A hover or round trip through its recipe must never spend any wood.
    let before = t.game.session.sim.player.pack.clone();
    let bench = RECIPES.iter().find(|c| c.out.id == id::WORKBENCH).unwrap();
    for (name, target) in [
        ("ingredient", l.ingredient(2)),
        ("materials", crafting::need_row(l.details(), bench, 0)),
    ] {
        t.game.input.cursor = target.mid() * t.game.ui.scale;
        t.frames(1);
        t.shot(name);
        click(&mut t, target, 0, false);
        assert_eq!(t.game.search_text(), item(id::LANTERN_PLANK).name);
        click(&mut t, l.previous_recipe(), 0, false);
        assert!(t.game.search_text().is_empty());
        assert_eq!(t.game.session.sim.player.pack, before);
    }
    click(&mut t, l.slot(2), 1, false);
    click(&mut t, l.slot(11), 1, false);
    click(&mut t, l.slot(12), 0, false);
    let pack = &t.game.session.sim.player.pack;
    assert_eq!((pack.slots[2].n, pack.slots[11].n, pack.slots[12].n), (7, 1, 6));
    t.game.input.cursor = l.slot(10).mid() * t.game.ui.scale;
    t.frames(1);
    t.shot("equip");
    click(&mut t, l.slot(10), 0, true);
    assert_eq!(t.game.session.sim.player.gear[1], Stack::new(it::COPPER_COAT, 1));
    click(&mut t, l.gear(1), 0, true);
    assert!(t.game.session.sim.player.gear[1].is_empty());
    assert_eq!(t.game.session.sim.player.pack.count(it::COPPER_COAT), 1);
    click(&mut t, l.tab(Group::Building), 0, false);
    click(&mut t, l.affordable(), 0, false);
    t.game.input.cursor = l.slot(2).mid() * t.game.ui.scale;
    t.frames(1);
    t.shot("craftable");
    click(&mut t, l.recipe(0), 1, false);
    click(&mut t, l.recipe(0), 0, true);
    assert_eq!(t.game.session.sim.player.pack.count(id::LANTERN_PLANK), 26);
    t.game.input.cursor = l.slot(11).mid() * t.game.ui.scale;
    for (from, to) in [(11, 8), (8, 11)] {
        let stack = t.game.session.sim.player.pack.slots[from];
        t.game.input.key(KeyCode::Digit9, true);
        t.game.input.text.push('9');
        t.frames(1);
        t.game.input.key(KeyCode::Digit9, false);
        t.frames(1);
        assert_eq!(t.game.session.sim.player.pack.slots[to], stack);
        assert!(t.game.search_text().is_empty());
    }
    click(&mut t, l.affordable(), 0, false);
    click(&mut t, l.search(false), 0, false);
    t.game.input.key(KeyCode::KeyE, true);
    t.game.input.text.push('e');
    t.frames(1);
    t.game.input.key(KeyCode::KeyE, false);
    for part in ["mber", " ", "poppy"] {
        t.game.input.text.push_str(part);
        t.frames(1);
    }
    assert_eq!(t.game.screen, Screen::Satchel);
    assert_eq!(t.game.search_text(), "ember poppy");
    let search = l.search(false);
    let clear = Rect { x: search.x + search.w - 34.0, w: 30.0, ..search };
    click(&mut t, clear, 0, false);
    assert!(t.game.search_text().is_empty());
    t.game.input.text.push_str("stew");
    t.frames(2);
    t.shot("stew");
    click(&mut t, clear, 0, false);
    t.game.input.text.push_str("pusher");
    t.frames(2);
    t.shot("pusher");
    t.game.input.text.push_str("zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz");
    t.frames(2);
    t.shot("empty");
    click(&mut t, l.tab(Group::Tools), 0, false);
    t.game.session.sim.player.mode = Mode::Shape;
    click(&mut t, l.recipe(0), 1, false);
    click(&mut t, l.slot(13), 0, false);
    assert_eq!(t.game.session.sim.player.pack.slots[13], Stack::new(item::catalogue()[0], 1));
    click(&mut t, l.recipe(0), 0, false);
    click(&mut t, l.slot(14), 0, false);
    assert_eq!(t.game.session.sim.player.pack.slots[14], Stack::new(item::catalogue()[0], 99));
    let pos = (0, 0, 0);
    t.game.session.sim.machines.insert(pos, Machine::Coffer(Inventory::with_size(30)));
    t.game.screen = Screen::Machine(pos);
    let l = BagLayout::machine(t.game.ui.size);
    click(&mut t, l.slot(14), 0, true);
    assert!(t.game.session.sim.player.pack.slots[14].is_empty());
    click(&mut t, l.coffer(0), 0, true);
    assert_eq!(t.game.session.sim.player.pack.count(item::catalogue()[0]), 100);
    click(&mut t, l.close(), 0, false);
    assert_eq!(t.game.screen, Screen::Play);
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn offscreen_pack_drags() {
    use crate::play::game::Screen;
    use crate::play::settings::Settings;
    use crate::playtest::Tester;
    use fellspar_core::save::Vault;
    use fellspar_core::sim::KILN_OUT;
    use winit::keyboard::KeyCode;

    fn pointer(t: &mut Tester, r: Rect, button: usize, down: bool) {
        t.game.input.cursor = r.mid() * t.game.ui.scale;
        t.game.input.button(button, down);
        t.frames(1);
    }

    let root = std::env::temp_dir().join(format!("fellspar-pack-drag-{}", std::process::id()));
    std::fs::create_dir(&root).expect("fresh synthetic save");
    let out = std::env::var_os("FELLSPAR_PACK_SHOTS").map(Into::into);
    let mut t = Tester::new(&root, out, (1280, 850), Settings { zoom: 1.5, ..Default::default() });
    t.game.session = Session::create(&root, "Drag test", 123, Mode::Wander, &t.game.settings).unwrap();
    t.game.session.sim.rules.spawns = false;
    t.game.session.sim.player.pack.slots[2] = Stack::new(id::LOAM, 12);
    t.game.session.save().unwrap();
    t.game.screen = Screen::Satchel;
    t.frames(1);
    let l = BagLayout::new(t.game.ui.size);
    pointer(&mut t, l.slot(2), 0, true);
    pointer(&mut t, l.slot(10), 0, false);
    // Grabbing the scrollbar, then crossing into the pack, must not start
    // a placement or accept a secondary click while scrolling.
    let area = l.area();
    let thumb = Rect::new(area.x + area.w + 6.0, area.y, 14.0, 20.0);
    pointer(&mut t, thumb, 0, true);
    assert!(t.game.ui.active.is_some());
    pointer(&mut t, l.slot(18), 1, true);
    pointer(&mut t, l.slot(18), 1, false);
    pointer(&mut t, thumb, 0, true);
    pointer(&mut t, thumb, 0, false);
    assert!(t.game.ui.active.is_none());
    assert_eq!(t.game.session.sim.player.pack.count(id::LOAM), 0);
    for i in [11, 12, 13, 12] {
        pointer(&mut t, l.slot(i), 0, true);
    }
    t.shot("split");
    // Advance the save timer without rendering a minute of frames.
    t.game.session.update(61.0, Default::default(), &mut None, &t.game.settings);
    t.frames(1);
    assert!(t.game.session.autosave_due());
    assert_eq!(Vault::header(&root).unwrap().player.pack.slots[2], Stack::new(id::LOAM, 12));
    assert_eq!(t.game.session.sim.player.pack.count(id::LOAM), 0);
    pointer(&mut t, l.slot(12), 0, false);
    t.frames(1);
    assert!(!t.game.session.autosave_due());
    t.game.session.finish_autosave();
    t.game.session.poll_autosave().unwrap();
    let saved = Vault::restore(Vault::header(&root).unwrap());
    assert_eq!(saved.player.pack, t.game.session.sim.player.pack);
    assert_eq!(saved.player.pack.slots[11..14], [Stack::new(id::LOAM, 4); 3]);
    assert_eq!(saved.player.pack.count(id::LOAM), 12);

    let pos = (0, 0, 0);
    t.game.session.sim.machines.insert(pos, Machine::Coffer(Inventory::with_size(30)));
    t.game.screen = Screen::Machine(pos);
    let l = BagLayout::machine(t.game.ui.size);
    pointer(&mut t, l.slot(11), 0, true);
    pointer(&mut t, l.slot(11), 0, false);
    for r in [l.coffer(0), l.coffer(1), l.coffer(0), l.slot(5)] {
        pointer(&mut t, r, 1, true);
    }
    t.shot("one-each");
    pointer(&mut t, l.slot(5), 1, false);
    let Machine::Coffer(inv) = &t.game.session.sim.machines[&pos] else { panic!() };
    assert_eq!(inv.slots[..2], [Stack::new(id::LOAM, 1); 2]);
    assert_eq!(inv.count(id::LOAM), 2);
    assert_eq!(t.game.session.sim.player.pack.slots[5], Stack::new(id::LOAM, 1));
    pointer(&mut t, l.slot(6), 0, true);
    pointer(&mut t, l.slot(6), 0, false);
    assert_eq!(t.game.session.sim.player.pack.count(id::LOAM), 10);

    // Escape before releasing must put the original stack away exactly once.
    pointer(&mut t, l.slot(12), 0, true);
    pointer(&mut t, l.slot(12), 0, false);
    pointer(&mut t, l.coffer(2), 0, true);
    pointer(&mut t, l.coffer(3), 0, true);
    t.game.input.key(KeyCode::Escape, true);
    t.frames(1);
    t.game.input.key(KeyCode::Escape, false);
    assert_eq!(t.game.screen, Screen::Play);
    let Machine::Coffer(inv) = &t.game.session.sim.machines[&pos] else { panic!() };
    assert_eq!(inv.count(id::LOAM), 2);
    assert_eq!(t.game.session.sim.player.pack.count(id::LOAM), 10);

    t.game.screen = Screen::Machine(pos);
    pointer(&mut t, l.slot(13), 0, true);
    pointer(&mut t, l.slot(13), 0, false);
    pointer(&mut t, l.coffer(3), 1, true);
    t.game.lost_focus();
    assert_eq!(t.game.screen, Screen::Pause);
    assert_eq!(t.game.session.sim.player.pack.count(id::LOAM), 10);
    let Machine::Coffer(inv) = &t.game.session.sim.machines[&pos] else { panic!() };
    assert_eq!(inv.count(id::LOAM), 2);

    let mut kiln = Inventory::with_size(3);
    kiln.slots[KILN_OUT] = Stack::new(it::IRON_BAR, 5);
    t.game.session.sim.machines.insert(pos, Machine::Kiln { slots: kiln.clone(), burn: 0.0, burn_max: 0.0, done: 0.0 });
    t.game.screen = Screen::Machine(pos);
    t.game.session.sim.player.pack.slots[21] = Stack::new(it::IRON_BAR, 9);
    pointer(&mut t, l.slot(21), 0, true);
    pointer(&mut t, l.slot(21), 0, false);
    pointer(&mut t, l.slot(22), 0, true);
    pointer(&mut t, l.kiln(KILN_OUT), 0, true);
    pointer(&mut t, l.kiln(KILN_OUT), 0, false);
    let Machine::Kiln { slots, .. } = &t.game.session.sim.machines[&pos] else { panic!() };
    assert_eq!(*slots, kiln);
    assert_eq!(t.game.session.sim.player.pack.slots[22], Stack::new(it::IRON_BAR, 9));

    pointer(&mut t, l.slot(22), 0, true);
    pointer(&mut t, l.slot(22), 0, false);
    pointer(&mut t, l.slot(23), 1, true);
    pointer(&mut t, l.slot(24), 1, true);
    t.game.session.sim.player.dead = true;
    t.frames(1);
    assert_eq!(t.game.screen, Screen::Fallen);
    let sim = &t.game.session.sim;
    assert_eq!(sim.player.pack.count(it::IRON_BAR), 0);
    let drops: Vec<_> = sim.creatures.iter().filter(|c| c.item.id == it::IRON_BAR).map(|c| c.item).collect();
    assert_eq!(drops, [Stack::new(it::IRON_BAR, 9)]);
    drop(t);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
#[ignore = "requires a wgpu adapter"]
fn book_cache_replays_identical_pixels_and_tracks_changes() {
    use crate::play::settings::Settings;
    use crate::render::{Quality, Renderer, gpu::view, read_pixels};
    use wgpu::{TextureFormat, TextureUsages};
    let (gpu, _) = Gpu::new(None).expect("GPU");
    let fmt = TextureFormat::Rgba8UnormSrgb;
    let renderer = Renderer::new(gpu, fmt, 64, 64, Quality::default());
    let gpu = &renderer.gpu;
    let mut ui = Ui::new(gpu, fmt, &renderer.albedo);
    let mut cold = Bag::default();
    let mut live = Bag::default();
    let mut s = Session::backdrop(2026, &Settings::default());
    s.sim.player.pack = Inventory::default();
    s.sim.player.pack.slots[2] = Stack::new(id::LANTERN_LOG, 16);
    for (w,h,zoom) in [(1280,850,1.33),(1920,1080,1.0)] {
        let target = gpu.target("book cache exact pixels", w, h, fmt, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
        for (i,(mode,query,group,affordable)) in [
            (Mode::Wander,"",0,false),
            (Mode::Wander,"plank",0,true),
            (Mode::Wander,"",Group::Tools as usize+1,false),
            (Mode::Wander,"glass",0,false),
            (Mode::Wander,"ZZZ",0,false),
            (Mode::Shape,"",0,false),
            (Mode::Shape,"WICK",0,false),
            (Mode::Shape,"",2,false),
        ].into_iter().enumerate() {
            s.sim.player.mode = mode;
            s.sim.player.pack.slots[1] = Stack::new(id::LANTERN_PLANK, (i+1) as u16*3);
            for b in [&mut cold,&mut live] {
                b.search = query.into();
                b.group = group;
                b.shape_group = group;
                b.affordable = affordable;
                b.scroll = 0.0;
                b.pick = None;
            }
            for frame in 0..3 {
                // The cold path must evaluate every original input each
                // frame, while the other can retain matching list state.
                cold.recipes = Default::default();
                cold.catalogue = Default::default();
                let mut draw = |bag: &mut Bag| {
                    ui.begin(vec2(w as f32,h as f32),zoom,frame as f32/60.0);
                    ui.rect(Rect::new(0.0,0.0,ui.size.x,ui.size.y),ink::NOTE);
                    ui.mouse.at = BagLayout::new(ui.size).recipe(3).mid();
                    satchel(&mut ui,gpu,&mut s,bag);
                    let mut enc = gpu.device.create_command_encoder(&Default::default());
                    ui.finish(gpu,&mut enc,&view(&target));
                    gpu.queue.submit([enc.finish()]);
                    read_pixels(gpu,&target)
                };
                let before = draw(&mut cold);
                let after = draw(&mut live);
                assert!(before == after,"cached book differs at {w}x{h}, case {i}, frame {frame}");
                assert_eq!(cold.pick,live.pick);
            }
        }
        println!("book cache: 24 exact RGBA comparisons at {w}x{h}");
    }
}
