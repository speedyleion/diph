use eframe::egui::{Key, KeyboardShortcut, Modifiers};

pub(crate) fn save_shortcut() -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::CTRL, Key::S)
}

pub(crate) fn reload_shortcut() -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::NONE, Key::F5)
}

pub(crate) fn undo_shortcut() -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::CTRL, Key::Z)
}

pub(crate) fn redo_shortcut() -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::CTRL | Modifiers::SHIFT, Key::Z)
}
