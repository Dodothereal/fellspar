use super::*;
use crate::play::input::Input;
use crate::render::ui::Strike;
use fellspar_core::{creature::Kind, recipe::{RECIPES, Station}};
use winit::keyboard::KeyCode::*;

#[test]
fn shortcuts_and_page_turns_keep_travel_and_help_reachable() {
    for mode in [Mode::Shape, Mode::Wander] {
        assert_eq!(PAGES[first_page(Dimension::Aether, mode)].title, "Skyreach");
        assert_eq!(PAGES[first_page(Dimension::Cinder, mode)].title, "Cinderdeep");
    }
    assert_eq!(PAGES[first_page(Dimension::Surface, Mode::Wander)].title, "First tools");
    assert_eq!(PAGES[first_page(Dimension::Surface, Mode::Shape)].title, "Shape mode");
    assert_eq!(PAGES[3].title, "Travel");
    let keys = [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0];
    for (i, key) in keys.into_iter().enumerate() {
        let mut input = Input::default();
        input.key(key, true);
        assert_eq!(input.digit(), Some(i));
        assert_eq!(KEYS[i], ((i + 1) % 10).to_string());
        assert_eq!(turn_page(i, 1), (i + 1) % GUIDE_PAGES);
        assert_eq!(turn_page(turn_page(i, 1), -1), i);
    }
}

#[test]
fn wildlife_and_workbench_samples_match_the_game() {
    for ((icon, name, ..), kind) in PAGES[8].entries.into_iter().zip([Kind::Bramblehart, Kind::Frostfox, Kind::Sailwing, Kind::Ribbonray]) {
        assert!(matches!(icon, Animal(_)));
        assert_eq!(name, kind.traits().name);
    }
    let mut ids = Vec::new();
    for (icon, ..) in PAGES[9].entries {
        let Samples(bases) = icon else { panic!("missing block samples") };
        let mut slots: Vec<Rect> = Vec::new();
        for (slot, id) in samples(bases) {
            assert!(slot.x >= 0.0 && slot.x + slot.w < icon.indent());
            assert!(slot.y >= 0.0 && slot.y + slot.h < 129.0);
            assert!(slots.iter().all(|other| other.x + other.w < slot.x || other.y + other.h < slot.y));
            assert!(RECIPES.iter().any(|r| r.out.id == id && r.at == Station::Bench));
            slots.push(slot);
            ids.push(id);
        }
    }
    ids.sort_unstable();
    assert_eq!(ids, (id::LIME_PLASTER..id::LIME_PLASTER + 20).collect::<Vec<_>>());
}

#[test]
fn ten_topics_clear_the_panorama_at_minimum_viewport() {
    let size = vec2(1280.0, 850.0);
    let r = panel_bounds(size, SIZE.x, SIZE.y);
    assert!(r.x >= 0.0 && r.y >= 52.0 && r.x + r.w <= size.x && r.y + r.h <= size.y);
    let mut end = r.y + 92.0;
    for i in 0..GUIDE_PAGES {
        let b = topic(r, i);
        assert!(b.y >= end + 4.0 && b.x + b.w < r.x + 360.0);
        end = b.y + b.h;
    }
    let picture = panorama(r).inset(-3.0);
    assert!(picture.y > end && picture.y + picture.h < r.y + r.h);
}

#[test]
fn guide_text_fits_at_fractional_scales() {
    // At 720 x 460 the limiting dimension is height. Sweep through
    // high-DPI sizes, including the half-pixel rounding of Ui::text_px.
    for scale in std::iter::once(460.0 / 850.0).chain((54..=510).map(|i| i as f32 * 0.01)) {
        // A full descender and the worst baseline rounding must clear
        // the next row, including the hint above the navigation buttons.
        for (face, size, gap) in [(Face::Body, 22.0, 30.0), (Face::Body, 20.0, 31.0), (Face::Bold, 26.0, 40.0)] {
            let px = (size * scale * 2.0_f32).round() * 0.5;
            let (g, _) = Strike::new(face, px).rasterize('g');
            let bottom = (px * 0.84 + 0.5 - g.ymin as f32) / scale;
            assert!(bottom < gap, "baseline overflows at {scale}");
        }
        let check = |face, size: f32, text: &str, room| {
            assert!(text.is_ascii());
            let strike = Strike::new(face, (size * scale * 2.0).round() * 0.5);
            let width = text.chars().map(|c| strike.advance(c)).sum::<f32>() / scale;
            assert!(width <= room, "{text} needs {width} of {room} at {scale}");
        };
        check(Face::Body, 20.0, NOTE, SIZE.x - 390.0);
        for page in &PAGES {
            check(Face::Bold, 22.0, page.title, 288.0 - 54.0 - 10.0);
            check(Face::Body, 20.0, page.entries[0].0.hint(), SIZE.x - 360.0 - 30.0);
            for (picture, title, first, second) in page.entries {
                let room = SIZE.x - 360.0 - picture.indent() - 30.0;
                check(Face::Bold, 26.0, title, room);
                for line in [first, second] {
                    check(Face::Body, 22.0, line, room);
                }
            }
        }
    }
}
