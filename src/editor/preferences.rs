//! Per-tool defaults shared by capture, image editing and live annotation.
use super::{Editor, Style, Tool};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub(super) blur: bool,
    dim: u8,
    pen_widths: [u8; 3],
    sticky: bool,
    styles: BTreeMap<Tool, Style>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            blur: false,
            dim: 50,
            pen_widths: [3, 22, 22],
            sticky: false,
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
        self.dim = self.dim.min(100);
        for (i, width) in self.pen_widths.iter_mut().enumerate() {
            *width = (*width).clamp(1, if i == 0 { 24 } else { 64 });
        }
        for (&tool, style) in &mut self.styles {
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
    #[test]
    fn tool_defaults_survive_restart_without_saving_typed_notes() {
        let mut editor = Editor::new(Arc::new(Scene::chart()), 1.);
        editor.all();
        editor.choose(Tool::Box);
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
        assert_eq!(
            (next.style.width, next.style.inside, next.style.stroke),
            (11., 0xff0011, 0x125634)
        );
        next.choose(Tool::Oval);
        assert!(!next.style.fill);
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
