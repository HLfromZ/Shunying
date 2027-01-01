use super::*;
pub(super) const UNDO: u8 = 11;
pub(super) const REDO: u8 = 12;
pub(super) const CANCEL: u8 = 13;
pub(super) const SLIDER: u8 = 19;
pub(super) const FILL: u8 = 20;
pub(super) const ACTION_START: u8 = 21;
pub(super) const ACTION_END: u8 = 25;
pub(super) const FULL: u8 = 26;
pub(super) const RECORD: u8 = 27;
pub(super) const CANCEL_RECORD: u8 = 28;
pub(super) const WINDOW: u8 = 29;
pub(super) const HANDLE: u8 = 30;

#[derive(Clone, Copy)]
pub(super) enum Command {
    Finish(Intent),
    Pointer,
    Sticky,
    Clear,
    Delete,
}
pub(super) struct ActionButton {
    pub(super) name: &'static str,
    pub(super) icon: Icon,
    help: &'static str,
    pub(super) command: Command,
}
impl ActionButton {
    const fn new(name: &'static str, icon: Icon, help: &'static str, command: Command) -> Self {
        Self {
            name,
            icon,
            help,
            command,
        }
    }
    pub(super) fn run(&self, editor: &mut Editor) -> Option<Intent> {
        match self.command {
            Command::Finish(intent) => return Some(intent),
            Command::Pointer => editor.choose(Tool::Crop),
            Command::Sticky => editor.toggle_sticky(),
            Command::Clear => editor.clear(false),
            Command::Delete => editor.delete(),
        }
        None
    }
    pub(super) fn active(&self, editor: &Editor) -> bool {
        match self.command {
            Command::Pointer => editor.tool == Tool::Crop,
            Command::Sticky => editor.sticky,
            _ => false,
        }
    }
    pub(super) fn tip(&self) -> String {
        if let Command::Finish(Intent::Save) = self.command {
            format!(
                "{} {} · PNG G",
                crate::locale::t(self.name),
                crate::shell::command('S')
            )
        } else {
            self.help.into()
        }
    }
}
pub(super) fn actions(live: bool) -> &'static [ActionButton; 5] {
    use Command::*;
    const CAPTURE: [ActionButton; 5] = [
        ActionButton::new("滚动", Icon::Layers, "全向拼接", Finish(Intent::Scroll)),
        ActionButton::new("识别", Icon::WholeWord, "识别文字 O", Finish(Intent::Ocr)),
        ActionButton::new(
            "贴图",
            Icon::Pin,
            if cfg!(windows) {
                "贴图 P"
            } else {
                "贴图 T"
            },
            Finish(Intent::Pin),
        ),
        ActionButton::new("保存", Icon::Save, "保存", Finish(Intent::Save)),
        ActionButton::new("复制", Icon::Copy, "复制 ↵", Finish(Intent::Copy)),
    ];
    const LIVE: [ActionButton; 5] = [
        ActionButton::new("指针", Icon::Navigation, "鼠标指针", Pointer),
        ActionButton::new("常驻", Icon::Pin, "保持常驻", Sticky),
        ActionButton::new("清空", Icon::Trash, "清空画布", Clear),
        ActionButton::new("删除", Icon::Eraser, "删除选中", Delete),
        ActionButton::new(
            "收起",
            Icon::ChevronDown,
            "隐藏工具栏",
            Finish(Intent::Cancel),
        ),
    ];
    if live { &LIVE } else { &CAPTURE }
}

pub(super) const BRIGHTNESS: u8 = 31;
pub(super) const WHITE: u8 = 32;
pub(super) const BRIGHT_END: u8 = 35;
