use diph_core::{DiffAlgorithm, Theme};
use eframe::egui;

use crate::{keymap, menu::MenuAction};

pub struct MenuBar {
    theme: &'static str,
    diff_algorithm: &'static str,
}

impl MenuBar {
    pub fn new(
        theme: &str,
        diff_algorithm: &str,
        _wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let theme = Theme::names()
            .find(|&name| name == theme)
            .unwrap_or_else(|| Theme::names().next().expect("there is a default theme"));
        let diff_algorithm = DiffAlgorithm::names()
            .find(|&name| name == diff_algorithm)
            .unwrap_or_else(|| DiffAlgorithm::default().into());
        Self {
            theme,
            diff_algorithm,
        }
    }

    /// Shows the bar at the top of `ui` and returns its selected actions.
    pub fn ui(&mut self, ui: &mut egui::Ui) -> Vec<MenuAction> {
        let mut actions = Vec::new();
        egui::Panel::top("menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    let save = egui::Button::new("Save")
                        .shortcut_text(ui.ctx().format_shortcut(&keymap::save_shortcut()));
                    if ui.add(save).clicked() {
                        actions.push(MenuAction::Save);
                        ui.close();
                    }
                    let reload = egui::Button::new("Reload")
                        .shortcut_text(ui.ctx().format_shortcut(&keymap::reload_shortcut()));
                    if ui.add(reload).clicked() {
                        actions.push(MenuAction::Reload);
                        ui.close();
                    }
                });
                ui.menu_button("Edit", |ui| {
                    let undo = egui::Button::new("Undo")
                        .shortcut_text(ui.ctx().format_shortcut(&keymap::undo_shortcut()));
                    if ui.add(undo).clicked() {
                        actions.push(MenuAction::Undo);
                        ui.close();
                    }
                    let redo = egui::Button::new("Redo")
                        .shortcut_text(ui.ctx().format_shortcut(&keymap::redo_shortcut()));
                    if ui.add(redo).clicked() {
                        actions.push(MenuAction::Redo);
                        ui.close();
                    }
                });
                ui.menu_button("View", |ui| {
                    ui.menu_button("Themes", |ui| {
                        if let Some(name) = radio_buttons(ui, Theme::names(), &mut self.theme) {
                            actions.push(MenuAction::Theme(name.to_owned()));
                        }
                    });
                    ui.menu_button("Diff Algorithm", |ui| {
                        if let Some(name) =
                            radio_buttons(ui, DiffAlgorithm::names(), &mut self.diff_algorithm)
                        {
                            actions.push(MenuAction::DiffAlgorithm(name.to_owned()));
                        }
                    });
                });
            })
        });
        actions
    }
}

fn radio_buttons(
    ui: &mut egui::Ui,
    names: impl Iterator<Item = &'static str>,
    selected: &mut &'static str,
) -> Option<&'static str> {
    for name in names {
        if ui.selectable_label(name == *selected, name).clicked() {
            *selected = name;
            return Some(name);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use egui_kittest::{Harness, kittest::Queryable as _};

    use super::*;

    #[test]
    fn picking_diff_algorithm_emits_action_and_updates_selection() {
        let state = (
            MenuBar::new(
                Theme::default().name(),
                DiffAlgorithm::default().into(),
                || {},
            ),
            Vec::new(),
        );
        let mut harness = Harness::new_ui_state(
            |ui, (menu, actions): &mut (MenuBar, Vec<MenuAction>)| {
                actions.extend(menu.ui(ui));
            },
            state,
        );
        harness.run();

        harness.get_by_label("View").click();
        harness.run();
        harness.get_by_label("Diff Algorithm").click();
        harness.run();
        harness.get_by_label("Patience").click();
        harness.run();

        assert_eq!(
            harness.state().1,
            [MenuAction::DiffAlgorithm("Patience".to_owned())]
        );
        assert_eq!(harness.state().0.diff_algorithm, "Patience");
    }

    #[test]
    fn picking_theme_emits_theme_action_and_updates_selection() {
        let theme = Theme::names()
            .find(|&name| name != Theme::default().name())
            .expect("there is more than one theme");
        let state = (
            MenuBar::new(
                Theme::default().name(),
                DiffAlgorithm::default().into(),
                || {},
            ),
            Vec::new(),
        );
        let mut harness = Harness::new_ui_state(
            |ui, (menu, actions): &mut (MenuBar, Vec<MenuAction>)| {
                actions.extend(menu.ui(ui));
            },
            state,
        );
        harness.run();

        harness.get_by_label("View").click();
        harness.run();
        harness.get_by_label("Themes").click();
        harness.run();
        harness.get_by_label(theme).click();
        harness.run();

        assert_eq!(harness.state().1, [MenuAction::Theme(theme.to_owned())]);
        assert_eq!(harness.state().0.theme, theme);
    }
}
