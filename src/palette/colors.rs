// Shared swatches on the annotation toolbar. Positions are in logical points.
use super::*;
use crate::editor::RECENT_COLORS;

pub(super) const ROW: f32 = 36.;
pub(super) const FAVORITE: u8 = BRIGHT_END + 1;
const FIRST: u8 = FAVORITE + 1;
const PAGE: usize = 8;
const PREV: u8 = FIRST + PAGE as u8;
const NEXT: u8 = PREV + 1;
const RECENT: u8 = NEXT + 1;
pub(super) const LAST: u8 = RECENT + RECENT_COLORS as u8 - 1;

pub(super) fn slot(id: u8, r: Rect) -> Rect {
    let (x, w) = match id {
        FAVORITE => (12., 104.),
        PREV => (316., 22.),
        NEXT => (338., 22.),
        RECENT..=LAST => (442. + f32::from(id - RECENT) * 25., 25.),
        _ => (120. + f32::from(id - FIRST) * 24., 24.),
    };
    Rect::new(r.x + x, r.y + r.h - 72., w, 28.)
}

impl Palette {
    pub(super) fn clamp_favorite_page(&mut self, ed: &Editor) {
        self.favorite_page = self
            .favorite_page
            .min(ed.favorites().len().saturating_sub(1) / PAGE);
    }
    fn color_at(&self, ed: &Editor, id: u8) -> Option<u32> {
        match id {
            RECENT..=LAST => ed.recent().get((id - RECENT) as usize).copied(),
            FIRST..PREV => ed
                .favorites()
                .get(self.favorite_page * PAGE + (id - FIRST) as usize)
                .copied(),
            _ => None,
        }
    }

    fn favorite_target(&self, ed: &Editor) -> Option<u32> {
        self.field
            .as_deref()
            .map_or_else(|| Some(self.colour(ed)), hex)
    }

    pub(super) fn color_control(&self, ed: &Editor, p: (f32, f32), r: Rect) -> Option<u8> {
        (FAVORITE..=LAST).find(|&id| {
            hit(slot(id, r), p)
                && match id {
                    FAVORITE => self.favorite_target(ed).is_some(),
                    PREV => self.favorite_page > 0,
                    NEXT => (self.favorite_page + 1) * PAGE < ed.favorites().len(),
                    _ => self.color_at(ed, id).is_some(),
                }
        })
    }

    pub(super) fn color_tip(&self, ed: &Editor, id: u8) -> String {
        match id {
            FAVORITE
                if self
                    .favorite_target(ed)
                    .is_some_and(|v| ed.favorites().contains(&v)) =>
            {
                "取消收藏".into()
            }
            FAVORITE => "收藏颜色".into(),
            PREV => "上一页".into(),
            NEXT => "下一页".into(),
            _ => self
                .color_at(ed, id)
                .map(|v| format!("#{v:06X}"))
                .unwrap_or_default(),
        }
    }

    pub(super) fn color_action(&mut self, ed: &mut Editor, id: u8) {
        match id {
            FAVORITE => {
                let Some(rgb) = self.favorite_target(ed) else {
                    return;
                };
                if rgb != self.colour(ed) {
                    self.assign(ed, rgb);
                }
                let removing = ed.favorites().contains(&rgb);
                ed.toggle_favorite(rgb);
                if removing {
                    self.clamp_favorite_page(ed)
                } else {
                    self.favorite_page = 0
                }
            }
            PREV => self.favorite_page -= 1,
            NEXT => self.favorite_page += 1,
            _ => {
                if let Some(rgb) = self.color_at(ed, id) {
                    self.assign(ed, rgb)
                }
            }
        }
    }

    pub(super) fn draw_colors(&self, c: &mut Canvas, ed: &Editor, r: Rect) {
        let b = slot(FAVORITE, r);
        let y = b.y + 14.;
        let target = self.favorite_target(ed);
        let saved = target.is_some_and(|rgb| ed.favorites().contains(&rgb));
        let hovering = self.hot == Some(FAVORITE);
        c.tile(Rect::new(b.x, b.y - 4., r.w - 24., 1.), EDGE);
        c.button(
            b,
            if hovering {
                HOVER
            } else if saved {
                CHOSEN
            } else {
                FIELD
            },
        );
        chip(
            c,
            Rect::new(b.x + 4., b.y, 24., 28.),
            target.unwrap_or_else(|| self.colour(ed)),
            false,
            false,
        );
        c.symbol(
            Icon::Star,
            b.x + 39.,
            y,
            15.,
            if saved { ACTIVE } else { QUIET },
        );
        c.center(
            Rect::new(b.x + 48., b.y, 54., 28.),
            if saved { "已收藏" } else { "收藏" },
            13.,
            if target.is_none() {
                QUIET
            } else if saved {
                ACTIVE
            } else {
                LETTER
            },
        );
        c.tile(Rect::new(r.x + 366., b.y + 4., 1., 20.), EDGE);
        c.center(Rect::new(r.x + 372., b.y, 68., 28.), "最近使用", 13., QUIET);
        if ed.favorites().is_empty() {
            c.text(r.x + 130., y, "常用颜色可收藏到这里", 12., QUIET);
        }
        if ed.recent().is_empty() {
            c.text(r.x + 447., y, "选色后自动记录", 12., QUIET);
        }
        if ed.favorites().len() > PAGE {
            for (id, icon, enabled) in [
                (PREV, Icon::ChevronLeft, self.favorite_page > 0),
                (
                    NEXT,
                    Icon::ChevronRight,
                    (self.favorite_page + 1) * PAGE < ed.favorites().len(),
                ),
            ] {
                let a = slot(id, r);
                if self.hot == Some(id) {
                    c.button(a, HOVER)
                }
                c.symbol(
                    icon,
                    a.x + a.w / 2.,
                    y,
                    16.,
                    if enabled { LETTER } else { BAR_EDGE },
                );
            }
        }
        for id in FIRST..=LAST {
            if let Some(rgb) = self.color_at(ed, id) {
                chip(
                    c,
                    slot(id, r),
                    rgb,
                    self.colour(ed) == rgb,
                    self.hot == Some(id),
                )
            }
        }
    }
}

pub(super) fn chip(c: &mut Canvas, b: Rect, rgb: u32, selected: bool, hovered: bool) {
    let (x, y) = (b.x + b.w / 2., b.y + b.h / 2.);
    if selected || hovered {
        c.f.stroke_rounded(
            Rect::new(x - 11., y - 11., 22., 22.),
            6.,
            cpui_render::StrokeStyle::new(1.25),
            Color::hex(if selected { LETTER } else { QUIET }),
            c.clip,
        );
    }
    let tile = Rect::new(x - 8.5, y - 8.5, 17., 17.);
    c.f.rounded(tile, 4., Color::hex(rgb));
    let light = ((rgb >> 16) & 255) * 299 + ((rgb >> 8) & 255) * 587 + (rgb & 255) * 114 >= 128000;
    if !light {
        c.f.stroke_rounded(
            tile,
            4.,
            cpui_render::StrokeStyle::new(1.),
            Color::hex(QUIET).alpha(0.45),
            c.clip,
        );
    }
    if selected {
        c.icon(Glyph::Tick, x, y, if light { INK } else { LETTER })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Scene;
    use std::sync::Arc;
    #[test]
    fn hex_favorite_paging_and_reuse() {
        let mut e = Editor::new(Arc::new(Scene::chart()), 1.);
        e.all();
        e.choose(Tool::Box);
        let mut p = Palette::default();
        for value in ["", "123", "##112233", "+fffff", "invalid"] {
            p.field = Some(value.into());
            p.color_action(&mut e, FAVORITE);
            assert!(e.favorites().is_empty());
        }
        for i in 1..=9 {
            p.field = Some(format!("#{i:06x}"));
            p.color_action(&mut e, FAVORITE);
        }
        assert_eq!(e.favorites(), &[9, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(e.style.stroke, 9);
        p.color_action(&mut e, NEXT);
        p.color_action(&mut e, FIRST);
        assert_eq!(e.style.stroke, 1);
        assert_eq!(e.recent()[0], 1);
        p.color_action(&mut e, FAVORITE);
        assert_eq!(p.favorite_page, 0);
        assert_eq!(e.favorites().len(), 8);
        assert_eq!(e.style.stroke, 1);
        p.color_action(&mut e, RECENT + 1);
        assert_eq!(e.style.stroke, 9);
        assert_eq!(e.recent()[0], 9);
    }
    #[test]
    fn palette_rows_fit_each_supported_tool() {
        let mut e = Editor::new(Arc::new(Scene::chart()), 1.);
        for &(tool, _) in &TOOLS {
            e.choose(tool);
            if !Palette::color_tool(&e) {
                continue;
            }
            let h = Palette::height(&e);
            assert!(h <= Palette::MAX_HEIGHT);
            let r = Rect::new(0., 0., Palette::WIDTH, h);
            let track = Palette::brightness_track(&e).unwrap();
            for id in FAVORITE..=LAST {
                let b = slot(id, r);
                assert!(b.x >= 0. && b.x + b.w <= r.w && b.y >= 132. && b.y + b.h < track.y);
                if id != FAVORITE {
                    let prev = slot(id - 1, r);
                    assert!(prev.x + prev.w <= b.x);
                }
            }
        }
    }
}
