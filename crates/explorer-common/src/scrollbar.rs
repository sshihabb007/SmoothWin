// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar {
    pub top: i32,
    pub len: i32,
    pub page: i32,
    pub max: i32,
    pub min_thumb: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Grab(i32),
    Page(i32),
}

impl Bar {
    fn thumb_len(&self) -> i32 {
        let page = i64::from(self.page.max(1));
        let h = i64::from(self.len) * page / (page + i64::from(self.max));
        (h as i32).max(self.min_thumb)
    }

    pub fn thumb(&self, scroll: i32) -> Option<(i32, i32)> {
        if self.max <= 0 || self.len <= self.min_thumb {
            return None;
        }
        let h = self.thumb_len();
        let y = self.top + (i64::from(self.len - h) * i64::from(scroll.clamp(0, self.max)) / i64::from(self.max)) as i32;
        Some((y, y + h))
    }

    pub fn press(&self, scroll: i32, y: i32) -> Option<Press> {
        let (top, bottom) = self.thumb(scroll)?;
        Some(if y >= top && y < bottom {
            Press::Grab(y - top)
        } else {
            let by = if y < top { -self.page.max(1) } else { self.page.max(1) };
            Press::Page(scroll.saturating_add(by).clamp(0, self.max))
        })
    }

    pub fn drag(&self, grab: i32, y: i32) -> i32 {
        if self.thumb(0).is_none() {
            return 0;
        }
        let run = i64::from((self.len - self.thumb_len()).max(1));
        let at = i64::from(y) - i64::from(grab) - i64::from(self.top);
        ((at * i64::from(self.max) + run / 2).div_euclid(run)).clamp(0, i64::from(self.max)) as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: Bar = Bar { top: 100, len: 400, page: 400, max: 1200, min_thumb: 30 };

    #[test]
    fn thumb_drag_and_page_behave() {
        assert_eq!(BAR.thumb(0), Some((100, 200)));
        assert_eq!(BAR.thumb(1200), Some((400, 500)));
        assert_eq!(BAR.press(0, 120), Some(Press::Grab(20)));
        assert_eq!(BAR.drag(20, 270), 600);
        assert_eq!(BAR.press(0, 450), Some(Press::Page(400)));
        assert_eq!(Bar { max: 0, ..BAR }.thumb(0), None);
    }
}
