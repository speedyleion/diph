use std::sync::mpsc::{Receiver, channel};

use diph_core::{DiffAlgorithm, Theme};
use eframe::egui;
use muda::{
    CheckMenuItem, IsMenuItem, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
    accelerator::{Key as MudaKey, KeyAccelerator, Modifiers},
};

use crate::{keymap, menu::MenuAction};

const THEME_ID_PREFIX: &str = "theme:";
const ALGORITHM_ID_PREFIX: &str = "diff_algorithm:";

/// The app's menus in the system menu bar.
pub struct MenuBar {
    /// Keeps the menus alive.
    _bar: muda::Menu,
    /// The item of each theme, whose id is prefixed with [`THEME_ID_PREFIX`].
    themes: Vec<CheckMenuItem>,
    /// The item of each diff algorithm, whose id is prefixed with
    /// [`ALGORITHM_ID_PREFIX`].
    algorithms: Vec<CheckMenuItem>,
    events: Receiver<MenuEvent>,
}

impl MenuBar {
    /// Replaces the app's menus in the system menu bar, with `theme` and
    /// `diff_algorithm` picked. Choosing an item wakes the application event
    /// loop.
    pub fn new(theme: &str, diff_algorithm: &str, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let themes = check_items(Theme::names(), THEME_ID_PREFIX, theme);
        let algorithms = check_items(DiffAlgorithm::names(), ALGORITHM_ID_PREFIX, diff_algorithm);
        let bar =
            menu_bar(&themes, &algorithms).expect("menus are built from items without a parent");
        bar.init_for_nsapp();

        let (tx, events) = channel();
        MenuEvent::set_event_handler(Some(move |event| {
            let _ = tx.send(event);
            wake();
        }));
        Self {
            _bar: bar,
            themes,
            algorithms,
            events,
        }
    }

    /// Returns all recognized menu actions picked since the last call.
    pub fn ui(&mut self, _ui: &mut egui::Ui) -> Vec<MenuAction> {
        let picked: Vec<_> = self
            .events
            .try_iter()
            .filter_map(|event| parse_menu_event(&event.id.0))
            .collect();
        picked
            .into_iter()
            .map(|action| match action {
                MenuAction::Theme(picked) => {
                    select_checked(&self.themes, THEME_ID_PREFIX, &picked);
                    MenuAction::Theme(picked)
                }
                MenuAction::DiffAlgorithm(picked) => {
                    select_checked(&self.algorithms, ALGORITHM_ID_PREFIX, &picked);
                    MenuAction::DiffAlgorithm(picked)
                }
                action => action,
            })
            .collect()
    }
}

fn check_items<'a>(
    names: impl Iterator<Item = &'a str>,
    prefix: &str,
    selected: &str,
) -> Vec<CheckMenuItem> {
    names
        .map(|name| {
            CheckMenuItem::with_id(
                format!("{prefix}{name}"),
                name,
                true,
                name == selected,
                None,
            )
        })
        .collect()
}

fn select_checked(items: &[CheckMenuItem], prefix: &str, picked: &str) {
    // Choosing an item toggles it, so a chosen item that was already checked
    // would be unchecked.
    for item in items {
        item.set_checked(item.id().0.strip_prefix(prefix) == Some(picked));
    }
}

fn parse_menu_event(id: &str) -> Option<MenuAction> {
    match id {
        "save" => Some(MenuAction::Save),
        "reload" => Some(MenuAction::Reload),
        "undo" => Some(MenuAction::Undo),
        "redo" => Some(MenuAction::Redo),
        _ => id
            .strip_prefix(THEME_ID_PREFIX)
            .and_then(|name| Theme::names().find(|&candidate| candidate == name))
            .map(|name| MenuAction::Theme(name.to_owned()))
            .or_else(|| {
                id.strip_prefix(ALGORITHM_ID_PREFIX)
                    .and_then(|name| DiffAlgorithm::names().find(|&candidate| candidate == name))
                    .map(|name| MenuAction::DiffAlgorithm(name.to_owned()))
            }),
    }
}

/// The app menu macOS expects first, then File, Edit, and View with `themes`
/// and `algorithms`.
fn menu_bar(themes: &[CheckMenuItem], algorithms: &[CheckMenuItem]) -> muda::Result<muda::Menu> {
    let separator = PredefinedMenuItem::separator;
    let app = Submenu::with_items(
        "diph",
        true,
        &[
            &PredefinedMenuItem::about(None, None),
            &separator(),
            &PredefinedMenuItem::services(None),
            &separator(),
            &PredefinedMenuItem::hide(None),
            &PredefinedMenuItem::hide_others(None),
            &PredefinedMenuItem::show_all(None),
            &separator(),
            &PredefinedMenuItem::quit(None),
        ],
    )?;
    let theme_items: Vec<&dyn IsMenuItem> =
        themes.iter().map(|item| item as &dyn IsMenuItem).collect();
    let themes = Submenu::with_items("Themes", true, &theme_items)?;
    let algorithm_items: Vec<&dyn IsMenuItem> = algorithms
        .iter()
        .map(|item| item as &dyn IsMenuItem)
        .collect();
    let algorithms = Submenu::with_items("Diff Algorithm", true, &algorithm_items)?;
    let view = Submenu::with_items("View", true, &[&themes, &algorithms])?;
    let save = MenuItem::with_id("save", "Save", true, None);
    save.set_key_accelerator(accelerator(keymap::save_shortcut()))?;
    let reload = MenuItem::with_id("reload", "Reload", true, None);
    reload.set_key_accelerator(accelerator(keymap::reload_shortcut()))?;
    let file = Submenu::with_items("File", true, &[&save, &reload])?;
    let undo = MenuItem::with_id("undo", "Undo", true, None);
    undo.set_key_accelerator(accelerator(keymap::undo_shortcut()))?;
    let redo = MenuItem::with_id("redo", "Redo", true, None);
    redo.set_key_accelerator(accelerator(keymap::redo_shortcut()))?;
    let edit = Submenu::with_items("Edit", true, &[&undo, &redo])?;
    muda::Menu::with_items(&[&app, &file, &edit, &view])
}

fn accelerator(shortcut: egui::KeyboardShortcut) -> Option<KeyAccelerator> {
    let modifiers = [
        (shortcut.modifiers.command, Modifiers::META),
        (shortcut.modifiers.ctrl, Modifiers::CONTROL),
        (shortcut.modifiers.alt, Modifiers::ALT),
        (shortcut.modifiers.shift, Modifiers::SHIFT),
    ]
    .into_iter()
    .filter_map(|(pressed, modifier)| pressed.then_some(modifier))
    .fold(Modifiers::empty(), |modifiers, modifier| {
        modifiers | modifier
    });
    let key = match shortcut.logical_key {
        egui::Key::S => MudaKey::Character("s".to_owned()),
        egui::Key::R => MudaKey::Character("r".to_owned()),
        egui::Key::F => MudaKey::Character("f".to_owned()),
        egui::Key::Z => MudaKey::Character("z".to_owned()),
        _ => return None,
    };
    Some(KeyAccelerator::new(modifiers, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_maps_combined_modifiers_and_logical_key() {
        let shortcut = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::ALT,
            egui::Key::F,
        );

        assert_eq!(
            accelerator(shortcut),
            Some(KeyAccelerator::new(
                Modifiers::META | Modifiers::ALT,
                MudaKey::Character("f".to_owned()),
            )),
        );
    }

    #[yare::parameterized(
        save = { "save", Some(MenuAction::Save) },
        reload = { "reload", Some(MenuAction::Reload) },
        undo = { "undo", Some(MenuAction::Undo) },
        redo = { "redo", Some(MenuAction::Redo) },
        theme = { "theme:Nord", Some(MenuAction::Theme("Nord".to_owned())) },
        unknown_theme = { "theme:Unknown", None },
        diff_algorithm = {
            "diff_algorithm:Patience",
            Some(MenuAction::DiffAlgorithm("Patience".to_owned()))
        },
        unknown_algorithm = { "diff_algorithm:Unknown", None },
        unprefixed_algorithm_name = { "Patience", None },
    )]
    fn parse_menu_event(id: &str, expected: Option<MenuAction>) {
        assert_eq!(super::parse_menu_event(id), expected);
    }
}
