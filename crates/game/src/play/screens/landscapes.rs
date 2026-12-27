//! Small pixel landscapes shared by the atlas and the arrival screen.
//! Paint in aligned rectangles so the same art stays crisp at either size.
use super::*;

pub(super) fn landscape(ui: &mut Ui, mid: Vec2, px: f32, d: Dimension) {
    let edge = |centre: f32, x: i32, half: i32| (centre + (x - half) as f32 * px).round();
    let mut tile = |x: i32, y: i32, w: i32, h: i32, rgb| {
        let a = edge(mid.x, x, 16);
        let b = edge(mid.y, y, 10);
        let r = Rect::new(a, b, edge(mid.x, x + w, 16) - a, edge(mid.y, y + h, 10) - b);
        ui.rect(r, Ink::rgb(rgb));
    };
    match d {
        Dimension::Surface => {
            tile(0, 0, 32, 20, 0x78bde0);
            tile(0, 0, 32, 3, 0x599bd0);
            tile(0, 3, 32, 4, 0x6aadde);
            tile(0, 8, 32, 3, 0xb1dde3);
            tile(22, 2, 4, 4, 0xffdd8f);
            tile(23, 3, 2, 2, 0xfff7c7);
            for (x, y, w) in [(0, 3, 9), (12, 6, 6), (24, 5, 8)] {
                tile(x, y, w, 1, 0xe7fbff);
                tile(x + 2, y - 1, w - 4, 1, 0xe7fbff);
            }
            for (i, h) in [5,7,6,5,4,3,5,8,7,5,4,6,8,7,5,4].into_iter().enumerate() {
                let x = i as i32 * 2;
                tile(x, 15 - h, 2, h, if i < 9 { 0x608296 } else { 0x476d85 });
                if h >= 7 { tile(x, 15 - h, 2, h - 6, 0xd8e9e9); }
            }
            tile(0, 12, 32, 8, 0x377da2);
            tile(12, 14, 14, 1, 0x60b1c3);
            tile(15, 16, 5, 1, 0x9addd7);
            tile(19, 13, 4, 1, 0x9addd7);
            for (x, y, w) in [(0, 11, 12), (9, 12, 6), (23, 12, 9), (27, 11, 5)] {
                tile(x, y, w, 2, 0x417e5a);
                tile(x, y, w, 1, 0x73a954);
            }
            for (x, y, w) in [(0, 15, 8), (8, 16, 5), (13, 18, 5), (18, 19, 4), (22, 17, 4), (26, 15, 6)] {
                tile(x, y, w, 20 - y, 0x594030);
                tile(x, y, w, (20 - y).min(2), 0x70a037);
                tile(x, y, w, 1, 0xadd659);
            }
            tile(5, 8, 2, 7, 0x704133);
            tile(6, 9, 1, 6, 0x482f2b);
            tile(3, 5, 6, 6, 0x306346);
            tile(1, 7, 10, 3, 0x377945);
            tile(2, 6, 7, 3, 0x589345);
            tile(3, 5, 5, 2, 0x8bc34a);
            tile(1, 7, 3, 1, 0x8bc34a);
            tile(4, 4, 3, 1, 0xaed75c);
            tile(1, 14, 1, 1, 0xffc24d);
            tile(10, 15, 1, 1, 0xff8051);
            tile(29, 14, 1, 1, 0xfff5aa);
        }
        Dimension::Cinder => {
            tile(0, 0, 32, 20, 0xa63c36);
            tile(0, 0, 32, 3, 0x6c2c39);
            tile(0, 3, 32, 3, 0x87333a);
            tile(0, 8, 32, 6, 0xe36432);
            tile(12, 3, 5, 5, 0xffbb52);
            tile(13, 4, 3, 3, 0xef7135);
            tile(15, 4, 7, 1, 0xf39145);
            for (i, h) in [7,10,7,6,3,5,6,4,3,6,8,6,7,9,10,8].into_iter().enumerate() {
                tile(i as i32 * 2, 15 - h, 2, h, 0x77353e);
            }
            tile(0, 14, 32, 6, 0xce4224);
            tile(9, 14, 14, 1, 0xff9230);
            tile(14, 16, 12, 1, 0xff6d21);
            tile(13, 17, 6, 1, 0xffc546);
            tile(18, 19, 12, 1, 0xffc546);
            for (x, y, w) in [(0,3,4), (4,1,3), (7,5,2), (9,9,3), (12,11,2), (20,9,3), (23,5,3), (26,3,3), (29,7,3)] {
                tile(x, y, w, 15 - y, 0x3e2732);
                tile(x, y, 1, 15 - y, 0x2d2330);
                tile(x, y, w, 1, 0x854039);
            }
            for (x, y) in [(3,4), (7,6), (24,6), (29,8)] {
                tile(x, y, 2, 15 - y, 0xf75720);
                tile(x, y, 1, 15 - y, 0xffb52c);
                tile(x, y + 2, 1, 3, 0xffec8b);
                tile(x - 1, 14, 4, 1, 0xff891c);
            }
            for (x, y, w) in [(0,13,5), (5,15,4), (9,17,3), (12,19,4), (21,19,4), (25,17,4), (29,15,3)] {
                tile(x, y, w, 20 - y, 0x271f2b);
                tile(x, y, w, 1, 0x713538);
            }
            for (x, y) in [(1,2), (4,10), (9,3), (16,10), (22,2), (27,9)] {
                tile(x, y, 1, 1, 0xffcc66);
            }
        }
        Dimension::Aether => {
            tile(0, 0, 32, 20, 0x88aedf);
            tile(0, 0, 32, 3, 0x677ac5);
            tile(0, 3, 32, 3, 0x7d93da);
            tile(0, 10, 32, 10, 0xb1d5ed);
            tile(0, 16, 32, 4, 0xd5ccf7);
            for (x, y, w) in [(0,5,6), (0,15,12), (3,17,13), (11,11,12), (20,14,12), (23,3,9), (20,18,12)] {
                tile(x, y, w, 1, 0xf9eeff);
                tile(x + 2, y - 1, w - 4, 1, 0xf9eeff);
            }
            for (x, y, r) in [(26,6,3), (7,8,6), (20,12,5)] {
                for j in 0..r {
                    tile(x-r+j, y+j, (r-j)*2, 2, 0x564f8a);
                    tile(x-r+j, y+j, (r-j).max(1), 2, 0x8176b5);
                }
                tile(x-r, y, r*2, 1, 0x54a59c);
                tile(x-r, y-1, r*2, 1, 0x8df5d2);
                tile(x, y+r-1, 1, 3, 0xed87d5);
                tile(x-1, y+r-2, 1, 2, 0xffbae1);
            }
            tile(6, 3, 1, 4, 0x5b4b73);
            tile(3, 2, 7, 3, 0xe9a353);
            tile(2, 2, 7, 2, 0xffce62);
            tile(4, 1, 4, 2, 0xffeb87);
            tile(19, 8, 1, 3, 0x514976);
            tile(17, 6, 5, 3, 0x7854af);
            tile(16, 6, 5, 2, 0xb684eb);
            tile(18, 5, 3, 2, 0xe2a9fa);
            for (x, y) in [(13,3), (28,15)] {
                tile(x, y-1, 1, 3, 0xfff5de);
                tile(x-1, y, 3, 1, 0xfff5de);
            }
        }
    }
}
