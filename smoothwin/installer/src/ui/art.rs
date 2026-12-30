use super::draw::{ACCENT, GOOD, GREY, ON_ACCENT, Ui, WARN, argb, rgb, tile_color};
use super::layout::Box4;
use crate::features::FeatureId;

struct Pic<'a> {
    ui: &'a Ui,
    x: f32,
    y: f32,
    k: f32,
}

impl Pic<'_> {
    unsafe fn round(&self, rect: Box4, rad: f32, c: u32, a: u8) {
        let (l, t) = (self.x + rect[0] * self.k, self.y + rect[1] * self.k);
        unsafe {
            self.ui.shape([l, t, l + rect[2] * self.k, t + rect[3] * self.k], rad * self.k, argb(c, a));
        }
    }

    unsafe fn rect(&self, rect: Box4, c: u32, a: u8) {
        unsafe { self.round(rect, 2.5, c, a) };
    }

    unsafe fn circle(&self, cx: f32, cy: f32, r: f32, c: u32, a: u8) {
        let (l, t, d) = (self.x + (cx - r) * self.k, self.y + (cy - r) * self.k, 2.0 * r * self.k);
        unsafe { self.ui.ellipse([l, t, l + d, t + d], argb(c, a)) };
    }

    unsafe fn arc(&self, center: (f32, f32), r: f32, angles: (f32, f32), width: f32, color: u32) {
        let (l, t, d) = (self.x + (center.0 - r) * self.k, self.y + (center.1 - r) * self.k, 2.0 * r * self.k);
        unsafe { self.ui.arc([l, t, l + d, t + d], angles.0, angles.1, width * self.k, color) };
    }

    unsafe fn poly(&self, pts: &[(f32, f32)], c: u32, a: u8) {
        let mapped = self.map(pts);
        unsafe { self.ui.polygon(&mapped, argb(c, a)) };
    }

    unsafe fn line(&self, pts: &[(f32, f32)], w: f32, c: u32, a: u8) {
        let mapped = self.map(pts);
        unsafe { self.ui.polyline(&mapped, w * self.k, argb(c, a)) };
    }

    fn map(&self, pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
        pts.iter().map(|&(x, y)| (self.x + x * self.k, self.y + y * self.k)).collect()
    }
}

pub(crate) unsafe fn draw_feature_art(ui: &Ui, id: FeatureId, b: Box4, on: bool) {
    let bw = (b[2] - b[0]).max(1.0);
    let bh = (b[3] - b[1]).max(1.0);
    let k = (bw / 160.0).min(bh / 100.0);
    let p = Pic { ui, x: (b[0] + b[2] - 160.0 * k) / 2.0, y: (b[1] + b[3] - 100.0 * k) / 2.0, k };
    let c = if on { tile_color(id) } else { GREY };
    let ink = if on { rgb(156, 170, 190) } else { rgb(134, 143, 154) };
    let panel = if on { rgb(46, 54, 68) } else { rgb(198, 206, 215) };
    let white = rgb(248, 250, 252);

    unsafe {
        match id {
            FeatureId::StartSearch => {
                p.round([12.0, 8.0, 136.0, 22.0], 11.0, panel, 230);
                p.round([14.0, 10.0, 132.0, 18.0], 9.0, c, if on { 42 } else { 32 });
                p.arc((25.0, 18.0), 4.5, (0.0, 360.0), 2.0, argb(c, 255));
                p.line(&[(28.5, 21.5), (32.0, 25.0)], 2.0, c, 255);
                p.round([39.0, 16.5, 68.0, 4.5], 2.0, ink, 190);

                let tiles = [rgb(76, 194, 255), rgb(167, 139, 250), rgb(48, 209, 88), rgb(255, 179, 64), rgb(251, 113, 133), rgb(45, 212, 191), rgb(96, 165, 250), rgb(192, 132, 252)];
                for row in 0..2 {
                    for col in 0..4 {
                        let tx = 14.0 + col as f32 * 34.5;
                        let ty = 39.0 + row as f32 * 30.0;
                        let tc = if on { tiles[row * 4 + col] } else { GREY };
                        p.round([tx, ty, 28.0, 22.0], 6.0, panel, 210);
                        p.round([tx + 8.0, ty + 5.0, 12.0, 12.0], 3.5, tc, if on { 235 } else { 150 });
                    }
                }
            }
            FeatureId::Explorer => {
                p.round([6.0, 6.0, 148.0, 14.0], 4.0, panel, 220);
                p.round([10.0, 8.5, 42.0, 9.0], 3.0, c, if on { 235 } else { 170 });
                p.round([56.0, 9.5, 34.0, 7.0], 2.5, ink, 100);
                p.round([94.0, 9.5, 30.0, 7.0], 2.5, ink, 75);

                p.round([6.0, 24.0, 36.0, 70.0], 4.0, panel, 185);
                for (idx, y) in [32.0, 45.0, 58.0, 71.0].into_iter().enumerate() {
                    let row_c = if idx == 0 { c } else { ink };
                    p.round([11.0, y, 24.0, 5.0], 2.0, row_c, if idx == 0 { 220 } else { 130 });
                }

                p.round([46.0, 24.0, 108.0, 70.0], 4.0, panel, 125);
                for col in 0..3 {
                    for row in 0..2 {
                        let fx = 54.0 + col as f32 * 32.0;
                        let fy = 33.0 + row as f32 * 30.0;
                        p.round([fx, fy, 11.0, 6.0], 2.0, c, 235);
                        p.round([fx, fy + 3.5, 24.0, 16.5], 3.0, c, 255);
                        p.round([fx + 3.0, fy + 8.0, 18.0, 2.5], 1.0, white, if on { 95 } else { 120 });
                    }
                }
            }
            FeatureId::HomePanel => {
                p.round([10.0, 6.0, 140.0, 22.0], 11.0, panel, 235);
                p.round([16.0, 10.0, 14.0, 14.0], 4.0, c, 245);
                p.round([36.0, 12.5, 52.0, 4.0], 2.0, white, if on { 210 } else { 120 });
                p.round([36.0, 19.0, 34.0, 3.0], 1.5, ink, 150);
                p.poly(&[(128.0, 12.0), (138.0, 17.0), (128.0, 22.0)], if on { ACCENT } else { GREY }, 255);

                p.round([10.0, 34.0, 66.0, 60.0], 7.0, panel, 210);
                p.arc((43.0, 64.0), 18.0, (0.0, 360.0), 3.5, argb(ink, 70));
                p.arc((43.0, 64.0), 18.0, (-90.0, 245.0), 4.0, argb(if on { ACCENT } else { GREY }, 255));
                p.circle(43.0, 64.0, 3.0, white, if on { 220 } else { 160 });

                p.round([82.0, 34.0, 68.0, 60.0], 7.0, panel, 210);
                for (idx, y) in [45.0, 60.0, 75.0].into_iter().enumerate() {
                    let dot = if idx == 0 && on { GOOD } else { ink };
                    p.circle(93.0, y + 2.5, 3.5, dot, if idx == 0 { 245 } else { 140 });
                    p.round([102.0, y, if idx == 1 { 32.0 } else { 40.0 }, 5.0], 2.0, ink, if idx == 0 { 210 } else { 140 });
                }
            }
            FeatureId::Islands => {
                p.round([6.0, 6.0, 92.0, 50.0], 7.0, panel, 215);
                let g = [(12.0, 44.0), (25.0, 35.0), (36.0, 40.0), (48.0, 22.0), (61.0, 30.0), (74.0, 17.0), (92.0, 28.0)];
                let mut area = g.to_vec();
                area.push((92.0, 50.0));
                area.push((12.0, 50.0));
                p.poly(&area, c, 70);
                p.line(&g, 2.6, c, 255);

                p.round([104.0, 6.0, 50.0, 50.0], 7.0, panel, 215);
                p.arc((129.0, 31.0), 15.0, (0.0, 360.0), 3.0, argb(ink, 60));
                p.arc((129.0, 31.0), 15.0, (-90.0, 260.0), 3.2, argb(if on { ACCENT } else { GREY }, 255));
                p.arc((129.0, 31.0), 9.0, (0.0, 360.0), 2.6, argb(ink, 55));
                p.arc((129.0, 31.0), 9.0, (-90.0, 185.0), 2.8, argb(if on { rgb(192, 132, 252) } else { GREY }, 255));

                p.round([6.0, 62.0, 148.0, 30.0], 7.0, panel, 210);
                p.round([14.0, 71.0, 42.0, 12.0], 6.0, if on { WARN } else { GREY }, if on { 70 } else { 50 });
                p.round([17.0, 74.5, 24.0, 5.0], 2.5, if on { WARN } else { GREY }, 240);
                p.round([62.0, 71.0, 42.0, 12.0], 6.0, if on { ACCENT } else { GREY }, if on { 65 } else { 45 });
                p.round([66.0, 74.5, 28.0, 5.0], 2.5, if on { ACCENT } else { GREY }, 240);
                p.round([110.0, 71.0, 36.0, 12.0], 6.0, c, if on { 65 } else { 45 });
                p.round([115.0, 74.5, 22.0, 5.0], 2.5, c, 240);
            }
            FeatureId::Switcher => {
                p.round([6.0, 22.0, 46.0, 56.0], 6.0, panel, 185);
                p.round([10.0, 27.0, 38.0, 6.0], 2.0, ink, 110);
                p.round([10.0, 39.0, 28.0, 4.0], 1.5, ink, 90);
                p.round([10.0, 48.0, 34.0, 4.0], 1.5, ink, 80);

                p.round([108.0, 22.0, 46.0, 56.0], 6.0, panel, 185);
                p.round([112.0, 27.0, 38.0, 6.0], 2.0, ink, 110);
                p.round([112.0, 39.0, 30.0, 4.0], 1.5, ink, 90);
                p.round([112.0, 48.0, 24.0, 4.0], 1.5, ink, 80);

                p.round([48.0, 10.0, 64.0, 74.0], 8.0, c, 255);
                p.round([50.5, 12.5, 59.0, 69.0], 6.5, if on { rgb(26, 33, 44) } else { rgb(225, 230, 236) }, 255);
                p.round([54.0, 17.0, 52.0, 9.0], 3.0, c, if on { 215 } else { 155 });
                p.round([56.0, 32.0, 48.0, 24.0], 4.0, panel, 210);
                p.round([62.0, 39.0, 34.0, 5.0], 2.0, c, 220);
                p.round([56.0, 62.0, 36.0, 5.0], 2.0, ink, 160);

                for (idx, cx) in [68.0, 80.0, 92.0].into_iter().enumerate() {
                    p.circle(cx, 92.0, if idx == 1 { 3.5 } else { 2.5 }, if idx == 1 { c } else { ink }, if idx == 1 { 255 } else { 120 });
                }
            }
            FeatureId::Clipboard => {
                p.round([6.0, 8.0, 88.0, 24.0], 6.0, panel, 235);
                p.round([10.0, 12.0, 4.0, 16.0], 2.0, c, 255);
                p.round([20.0, 14.0, 54.0, 4.5], 2.0, white, if on { 220 } else { 140 });
                p.round([20.0, 22.0, 38.0, 3.5], 1.5, ink, 150);

                p.round([6.0, 38.0, 88.0, 22.0], 6.0, panel, 185);
                p.round([14.0, 44.0, 60.0, 4.0], 2.0, ink, 165);
                p.round([14.0, 51.5, 44.0, 3.5], 1.5, ink, 115);

                p.round([6.0, 66.0, 88.0, 22.0], 6.0, panel, 155);
                p.round([14.0, 72.0, 52.0, 4.0], 2.0, ink, 145);
                p.round([14.0, 79.5, 36.0, 3.5], 1.5, ink, 105);

                p.round([100.0, 8.0, 54.0, 80.0], 7.0, panel, 200);
                p.round([106.0, 14.0, 42.0, 34.0], 5.0, c, if on { 65 } else { 45 });
                p.circle(136.0, 23.0, 4.5, if on { WARN } else { white }, 240);
                p.poly(&[(108.0, 46.0), (122.0, 29.0), (132.0, 39.0), (138.0, 34.0), (146.0, 46.0)], c, 240);
                p.round([106.0, 54.0, 42.0, 28.0], 5.0, c, if on { 40 } else { 30 });
                p.round([112.0, 61.0, 30.0, 4.5], 2.0, c, 230);
                p.round([112.0, 70.0, 20.0, 4.0], 2.0, ink, 150);
            }
            FeatureId::VolumeQuick => {
                let tiles = [(8.0, 6.0, true, if on { ACCENT } else { GREY }), (82.0, 6.0, true, if on { rgb(167, 139, 250) } else { GREY }), (8.0, 31.0, false, ink), (82.0, 31.0, false, ink)];
                for (tx, ty, active, tc) in tiles {
                    p.round([tx, ty, 68.0, 20.0], 6.0, if active { tc } else { panel }, if active { 235 } else { 205 });
                    p.circle(tx + 12.0, ty + 10.0, 4.0, if active && on { ON_ACCENT } else { white }, if active { 235 } else { 150 });
                    p.round([tx + 22.0, ty + 7.5, 34.0, 5.0], 2.0, if active && on { ON_ACCENT } else { ink }, if active { 210 } else { 145 });
                }

                p.circle(14.0, 67.0, 5.0, if on { ACCENT } else { GREY }, 235);
                p.round([25.0, 63.0, 125.0, 8.0], 4.0, panel, 225);
                p.round([25.0, 63.0, 92.0, 8.0], 4.0, if on { ACCENT } else { GREY }, 255);
                p.circle(117.0, 67.0, 6.0, white, 255);

                p.circle(14.0, 85.0, 5.0, if on { WARN } else { GREY }, 235);
                p.round([25.0, 81.0, 125.0, 8.0], 4.0, panel, 225);
                p.round([25.0, 81.0, 74.0, 8.0], 4.0, c, 255);
                p.circle(99.0, 85.0, 6.0, white, 255);
            }
            FeatureId::TaskManager => {
                p.round([6.0, 6.0, 88.0, 46.0], 6.0, panel, 220);
                let g = [(12.0, 42.0), (24.0, 32.0), (36.0, 37.0), (50.0, 18.0), (64.0, 26.0), (76.0, 14.0), (88.0, 23.0)];
                let mut area = g.to_vec();
                area.push((88.0, 46.0));
                area.push((12.0, 46.0));
                p.poly(&area, c, 70);
                p.line(&g, 2.5, c, 255);

                p.round([100.0, 6.0, 54.0, 46.0], 6.0, panel, 220);
                p.arc((127.0, 29.0), 14.0, (0.0, 360.0), 3.0, argb(ink, 60));
                p.arc((127.0, 29.0), 14.0, (-90.0, 230.0), 3.2, argb(if on { ACCENT } else { GREY }, 255));

                p.round([6.0, 58.0, 148.0, 36.0], 6.0, panel, 195);
                for (idx, (y, bar_w, bar_c)) in [(65.0, 54.0, c), (75.0, 36.0, if on { ACCENT } else { GREY }), (85.0, 22.0, if on { WARN } else { GREY })].into_iter().enumerate() {
                    p.round([12.0, y, 42.0, 4.5], 2.0, ink, if idx == 0 { 220 } else { 150 });
                    p.round([62.0, y, bar_w, 4.5], 2.0, bar_c, 235);
                }
            }
            FeatureId::PhotoView => {
                p.round([10.0, 6.0, 140.0, 62.0], 7.0, panel, 225);
                p.round([16.0, 11.0, 128.0, 52.0], 5.0, c, if on { 48 } else { 32 });
                p.circle(122.0, 24.0, 6.5, if on { WARN } else { white }, 240);
                p.poly(&[(20.0, 61.0), (54.0, 28.0), (80.0, 48.0), (102.0, 34.0), (138.0, 61.0)], c, 235);

                for idx in 0..4 {
                    let tx = 14.0 + idx as f32 * 34.0;
                    let active = idx == 1;
                    p.round([tx, 74.0, 28.0, 20.0], 4.0, if active { c } else { panel }, if active { 235 } else { 200 });
                    p.round([tx + 4.0, 78.0, 20.0, 12.0], 2.5, if active { white } else { ink }, if active { 140 } else { 90 });
                }
            }
            FeatureId::DiskTools => {
                p.round([6.0, 6.0, 76.0, 60.0], 5.0, c, 230);
                p.round([86.0, 6.0, 68.0, 34.0], 5.0, if on { ACCENT } else { GREY }, 225);
                p.round([86.0, 44.0, 38.0, 22.0], 4.0, if on { GOOD } else { GREY }, 225);
                p.round([128.0, 44.0, 26.0, 22.0], 4.0, if on { rgb(167, 139, 250) } else { GREY }, 225);

                p.round([6.0, 74.0, 148.0, 18.0], 6.0, panel, 220);
                p.round([12.0, 80.0, 92.0, 6.0], 3.0, c, 240);
                p.round([108.0, 80.0, 38.0, 6.0], 3.0, ink, 110);
            }
            FeatureId::WinTools => {
                p.round([6.0, 10.0, 44.0, 80.0], 6.0, panel, 225);
                p.round([12.0, 18.0, 32.0, 6.0], 2.0, c, 235);
                for y in [32.0, 44.0, 56.0, 68.0] {
                    p.round([12.0, y, 28.0, 4.0], 2.0, ink, 175);
                }

                p.round([58.0, 10.0, 44.0, 80.0], 6.0, panel, 225);
                p.round([64.0, 17.0, 32.0, 14.0], 3.0, if on { ACCENT } else { GREY }, 195);
                for row in 0..3 {
                    for col in 0..3 {
                        let bx = 64.0 + col as f32 * 11.5;
                        let by = 38.0 + row as f32 * 15.0;
                        p.round([bx, by, 8.5, 10.0], 2.5, if row == 2 && col == 2 { c } else { ink }, if row == 2 && col == 2 { 240 } else { 150 });
                    }
                }

                p.round([110.0, 10.0, 44.0, 80.0], 6.0, panel, 225);
                p.circle(132.0, 44.0, 15.0, c, 230);
                p.poly(&[(127.0, 36.0), (141.0, 44.0), (127.0, 52.0)], if on { ON_ACCENT } else { white }, 255);
                p.round([116.0, 72.0, 32.0, 5.0], 2.5, ink, 130);
                p.round([116.0, 72.0, 19.0, 5.0], 2.5, c, 245);
            }
            FeatureId::Taskbar => {
                p.rect([12.0, 36.0, 136.0, 28.0], c, 220);
            }
        }
    }
}
