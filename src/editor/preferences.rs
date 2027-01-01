//! Per-tool defaults shared by capture, image editing and live annotation.
use super::{Editor, Style, Tool};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const RECENT_COLORS: usize = 8;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum ColorSlot {
    #[default]
    Stroke,
    Fill,
    Outline,
}

impl ColorSlot {
    pub fn read(self, style: &Style) -> u32 {
        match self {
            Self::Stroke => style.stroke,
            Self::Fill => style.inside,
            Self::Outline => style.outline.unwrap_or(style.stroke),
        }
    }
    fn write(self, style: &mut Style, rgb: u32) {
        match self {
            Self::Stroke => style.stroke = rgb,
            Self::Fill => style.inside = rgb,
            Self::Outline => style.outline = Some(rgb),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub(super) blur: bool,
    dim: u8,
    pen_widths: [u8; 3],
    sticky: bool,
    favorites: Vec<u32>,
    recent: Vec<u32>,
    styles: BTreeMap<Tool, Style>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            blur: false,
            dim: 50,
            pen_widths: [3, 22, 22],
            sticky: false,
            favorites: Vec::new(),
            recent: Vec::new(),
            styles: BTreeMap::new(),
        }
    }
}

impl Preferences {
    pub(super) fn get(&self, tool: Tool) -> Style {
        self.styles.get(&tool).cloned().unwrap_or_else(|| {
            let mut style = Style::default();
            if tool == Tool::Stamp {
                style.text = "瞬影".into()
            }
            style
        })
    }

    pub fn normalize(&mut self) {
        for colors in [&mut self.favorites, &mut self.recent] {
            let mut seen = HashSet::new();
            colors.retain(|&rgb| rgb <= 0xffffff && seen.insert(rgb));
        }
        self.recent.truncate(RECENT_COLORS);
        self.dim = self.dim.min(100);
        for (i, width) in self.pen_widths.iter_mut().enumerate() {
            *width = (*width).clamp(1, if i == 0 { 24 } else { 64 });
        }
        for (&tool, style) in &mut self.styles {
            style.brightness = style.brightness.clamp(10, 400);
            style.mask = style.mask.min(2);
            style.width = if tool == Tool::Pen {
                self.pen_widths[style.mask as usize] as f32
            } else {
                style.width.clamp(1., 24.)
            };
            style.size = style.size.clamp(10., 88.);
            style.opacity = style.opacity.clamp(0.05, 1.);
            if tool != Tool::Stamp {
                style.text.clear()
            }
        }
    }
}

impl Editor {
    pub fn apply_preferences(&mut self, prefs: &Preferences) {
        self.defaults = prefs.clone();
        self.layer.dim = prefs.dim as f32;
        self.sticky = prefs.sticky;
        self.preferences_changed = false;
    }

    pub fn changed_preferences(&mut self) -> Option<Preferences> {
        std::mem::take(&mut self.preferences_changed).then(|| self.defaults.clone())
    }

    pub fn favorites(&self) -> &[u32] {
        &self.defaults.favorites
    }
    pub fn recent(&self) -> &[u32] {
        &self.defaults.recent
    }
    pub fn toggle_favorite(&mut self, rgb: u32) {
        let favorites = &mut self.defaults.favorites;
        if let Some(i) = favorites.iter().position(|&c| c == rgb) {
            favorites.remove(i);
        } else {
            favorites.insert(0, rgb);
        }
        self.preferences_changed = true;
        self.touch()
    }

    // Picking a color while editing a mark changes only that channel for
    // subsequent strokes. Selecting the mark itself never changes defaults.
    pub fn pick_color(&mut self, slot: ColorSlot, rgb: u32) {
        let changed = slot.read(&self.style) != rgb
            || (slot == ColorSlot::Outline && self.style.outline.is_none());
        slot.write(&mut self.style, rgb);
        if let Some(previous) = &mut self.previous {
            slot.write(previous, rgb);
        }
        let mut style = self.defaults.get(self.tool);
        slot.write(&mut style, rgb);
        self.defaults.styles.insert(self.tool, style);
        let recent = &mut self.defaults.recent;
        recent.retain(|&c| c != rgb);
        recent.insert(0, rgb);
        recent.truncate(RECENT_COLORS);
        self.preferences_changed = true;
        if changed {
            self.apply_style(false)
        } else {
            self.touch()
        }
    }

    pub fn set_outline(&mut self, rgb: Option<u32>) {
        self.style.outline = rgb;
        if let Some(previous) = &mut self.previous {
            previous.outline = rgb;
        }
    }
    pub fn toggle_sticky(&mut self) {
        self.sticky = !self.sticky;
        self.defaults.sticky = self.sticky;
        self.preferences_changed = true;
    }

    pub(super) fn remember(&mut self) {
        if self.tool == Tool::Crop {
            return;
        }
        let mut style = self.style.clone();
        // Width and other non-color edits must not inherit an old mark's palette.
        if let Some(previous) = &self.previous {
            style.stroke = previous.stroke;
            style.inside = previous.inside;
            style.outline = previous.outline;
        }
        // Ordinary text is document content. Only the watermark is a reusable template.
        if self.tool != Tool::Stamp {
            style.text.clear()
        }
        if self.tool == Tool::Light {
            self.defaults.dim = self.layer.dim as u8;
        }
        if self.tool == Tool::Pen {
            self.defaults.pen_widths[style.mask as usize] = style.width as u8;
        }
        if matches!(self.tool, Tool::Blur | Tool::Pixel) {
            self.defaults.blur = self.tool == Tool::Blur;
        }
        if self.defaults.styles.get(&self.tool) != Some(&style) {
            self.defaults.styles.insert(self.tool, style);
        }
        self.preferences_changed = true;
    }

    pub fn pen_mode(&mut self, mask: u8) {
        self.style.mask = mask;
        self.style.width = self.defaults.pen_widths[mask as usize] as f32;
    }
    pub fn masking(&mut self, tool: Tool) {
        self.tool = tool;
        self.style = self.defaults.get(tool);
        self.restyle(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{editor::PathMode, scene::Scene, settings::Settings};
    use std::sync::Arc;
    fn canvas() -> Editor {
        let mut e = Editor::new(Arc::new(Scene::chart()), 1.);
        e.all();
        e
    }

    #[test]
    fn editing_one_channel_carries_only_that_color_into_the_next_stroke() {
        let mut e = canvas();
        e.choose(Tool::Box);
        e.style.fill = true;
        e.style.brightness = 250;
        e.restyle(false);
        e.pick_color(ColorSlot::Stroke, 0x223344);
        e.pick_color(ColorSlot::Fill, 0xbafced);
        e.pointer((50., 50.), true, false);
        e.pointer((140., 150.), false, true);
        e.style.brightness = 150;
        e.restyle(false);
        e.pick_color(ColorSlot::Stroke, 0xff2200);
        e.pick_color(ColorSlot::Fill, 0x025482);
        e.pointer((82., 88.), true, false);
        e.pointer((82., 88.), false, true);
        assert_eq!(e.selected(), Some(0));
        assert_eq!(e.recent(), &[0x025482, 0xff2200, 0xbafced, 0x223344]);
        e.pick_color(ColorSlot::Stroke, 0x3366bb);
        assert_eq!(e.layer.marks[0].color, 0x3366bb);
        assert_eq!(e.layer.marks[0].style.brightness, 250);
        assert_eq!(e.layer.marks[0].style.inside, 0xbafced);
        e.pointer((250., 50.), true, false);
        e.pointer((350., 150.), false, true);
        let next = &e.layer.marks[1].style;
        assert_eq!(
            (next.stroke, next.inside, next.brightness),
            (0x3366bb, 0x025482, 150)
        );
        e.undo(false);
        e.undo(false);
        assert_eq!(e.layer.marks[0].color, 0x223344);
        e.pointer((82., 88.), true, false);
        e.pointer((90., 94.), false, true);
        e.style.width = 7.;
        e.restyle(false);
        e.reset();
        assert_eq!(e.style.stroke, 0x3366bb);
        let mut next = canvas();
        next.apply_preferences(&e.changed_preferences().unwrap());
        next.choose(Tool::Box);
        assert_eq!((next.style.stroke, next.style.inside), (0x3366bb, 0x025482));
        assert_eq!(next.recent()[0], 0x3366bb);
    }

    #[test]
    fn explicit_pick_on_matching_old_mark_still_sets_the_default() {
        let mut e = canvas();
        e.choose(Tool::Arrow);
        e.pick_color(ColorSlot::Stroke, 0x112233);
        e.pointer((40., 90.), true, false);
        e.pointer((140., 90.), false, true);
        e.pick_color(ColorSlot::Stroke, 0x98abcd);
        e.pointer((80., 90.), true, false);
        e.pointer((80., 90.), false, true);
        assert_eq!(e.selected(), Some(0));
        e.pick_color(ColorSlot::Stroke, 0x112233);
        e.reset();
        assert_eq!(e.style.stroke, 0x112233);
        assert_eq!(e.recent(), &[0x112233, 0x98abcd]);
        e.undo(false);
        assert!(e.layer.marks.is_empty());
    }

    #[test]
    fn colors_are_shared_but_tool_defaults_remain_independent() {
        let mut e = canvas();
        e.choose(Tool::Text);
        e.style.fill = true;
        e.restyle(false);
        e.pick_color(ColorSlot::Stroke, 0xabcdef);
        e.pick_color(ColorSlot::Fill, 0);
        e.pick_color(ColorSlot::Outline, 0x001234);
        e.toggle_favorite(0x001234);
        e.toggle_favorite(0xabcdef);
        e.choose(Tool::Pen);
        assert_eq!(e.style, Style::default());
        for rgb in 1..=12 {
            e.pick_color(ColorSlot::Stroke, rgb)
        }
        e.pick_color(ColorSlot::Stroke, 9);
        let saved = toml::to_string_pretty(&e.changed_preferences().unwrap()).unwrap();
        let mut next = canvas();
        next.live = true;
        next.apply_preferences(&toml::from_str(&saved).unwrap());
        assert_eq!(next.favorites(), &[0xabcdef, 0x001234]);
        assert_eq!(next.recent(), &[9, 12, 11, 10, 8, 7, 6, 5]);
        next.choose(Tool::Text);
        assert_eq!(
            (next.style.stroke, next.style.inside, next.style.outline),
            (0xabcdef, 0, Some(0x001234))
        );
        next.toggle_favorite(0xabcdef);
        assert_eq!(next.favorites(), &[0x001234]);
        next.choose(Tool::Pen);
        assert_eq!(next.style.stroke, 9);
        assert_eq!(next.recent()[0], 9);
    }

    #[test]
    fn old_profiles_and_out_of_range_swatches_load_safely() {
        let mut prefs: Preferences =
            toml::from_str("[styles.line]\nstroke=123456\nbrightness=400").unwrap();
        assert!(prefs.favorites.is_empty() && prefs.recent.is_empty());
        prefs.favorites = vec![0xffffff, 0xfff0000, 0x111111, 0xffffff, 0];
        prefs.recent = vec![5, 1, 5, 2, 3, 4, 6, 7, 8, 9];
        prefs.normalize();
        assert_eq!(prefs.favorites, [0xffffff, 0x111111, 0]);
        assert_eq!(prefs.recent, [5, 1, 2, 3, 4, 6, 7, 8]);
        let style = prefs.get(Tool::Line);
        assert_eq!((style.stroke, style.brightness), (123456, 400));
    }

    #[test]
    fn tool_defaults_survive_restart_without_saving_typed_notes() {
        let mut editor = Editor::new(Arc::new(Scene::chart()), 1.);
        editor.all();
        editor.choose(Tool::Box);
        editor.style.brightness = 275;
        editor.style.width = 11.;
        editor.style.stroke = 0x125634;
        editor.style.fill = true;
        editor.style.inside = 0xff0011;
        editor.restyle(false);
        editor.choose(Tool::Line);
        editor.choose(Tool::Line);
        editor.choose(Tool::Text);
        editor.style.size = 42.;
        editor.style.text = "private note".into();
        editor.style.outline = Some(0xff1100);
        editor.restyle(false);
        editor.choose(Tool::Stamp);
        editor.set_tiling(false);
        editor.style.text = "sample".into();
        editor.style.opacity = 0.75;
        editor.restyle(false);
        editor.choose(Tool::Pixel);
        editor.style.width = 8.;
        editor.restyle(false);
        editor.masking(Tool::Blur);
        editor.style.width = 17.;
        editor.restyle(false);
        editor.choose(Tool::Pen);
        editor.style.width = 6.;
        editor.restyle(false);
        editor.pen_mode(2);
        editor.style.width = 30.;
        editor.restyle(false);
        editor.choose(Tool::Light);
        editor.style.oval = true;
        editor.layer.dim = 72.;
        editor.restyle(false);
        editor.toggle_sticky();
        let profile = Settings {
            annotations: editor.changed_preferences().unwrap(),
            ..Settings::default()
        };
        assert!(editor.changed_preferences().is_none());
        let folder = crate::settings::file(&std::env::temp_dir(), "remember");
        std::fs::create_dir(&folder).unwrap();
        profile.save(&folder).unwrap();
        assert!(
            !std::fs::read_to_string(folder.join("profile.toml"))
                .unwrap()
                .contains("private note")
        );
        let prefs = Settings::load(&folder).unwrap();
        assert_eq!(prefs, profile);
        let mut next = Editor::new(Arc::new(Scene::chart()), 0.5);
        next.live = true;
        next.all();
        next.apply_preferences(&prefs.annotations);
        assert!(next.sticky);
        next.choose(Tool::Box);
        assert!(next.style.fill);
        assert_eq!(next.style.brightness, 275);
        assert_eq!(
            (next.style.width, next.style.inside, next.style.stroke),
            (11., 0xff0011, 0x125634)
        );
        next.choose(Tool::Oval);
        assert!(!next.style.fill);
        assert_eq!(next.style.brightness, 100);
        next.choose(Tool::Line);
        assert_eq!(next.style.line, PathMode::Polyline);
        next.choose(Tool::Text);
        assert_eq!(next.style.size, 42.);
        assert_eq!(next.style.outline, Some(0xff1100));
        assert!(next.style.text.is_empty());
        next.choose(Tool::Stamp);
        assert!(!next.style.tiled);
        assert_eq!(next.style.text, "sample");
        assert_eq!(next.style.opacity, 0.75);
        next.choose(Tool::Pixel);
        assert_eq!((next.tool, next.style.width), (Tool::Blur, 17.));
        next.choose(Tool::Pixel);
        assert_eq!((next.tool, next.style.width), (Tool::Pixel, 8.));
        next.choose(Tool::Pen);
        assert_eq!((next.style.mask, next.style.width), (2, 30.));
        next.pen_mode(0);
        assert_eq!(next.style.width, 6.);
        next.choose(Tool::Light);
        assert!(next.style.oval);
        assert_eq!(next.layer.dim, 72.);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
