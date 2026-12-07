use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use diph_core::{Buffer, DiffAlgorithm, SideBySide, Theme};
use eframe::egui;

use crate::menu::{MenuAction, MenuBar};
use crate::palette::Palette;
use crate::review;
use crate::text_view::{SaveTarget, TextView, ViewEvent};

pub(crate) struct SideFile {
    /// The name shown above the side.
    pub(crate) label: PathBuf,
    /// Where the side is read from and saved to.
    pub(crate) path: PathBuf,
    /// Whether the source text can be saved without replacing invalid bytes.
    pub(crate) saveable: bool,
}

#[derive(Debug)]
pub(crate) enum FileLoadError {
    Read(anyhow::Error),
    Binary,
}

/// The key the name of the picked theme is saved under between runs.
const THEME_KEY: &str = "theme";
/// The key the name of the picked diff algorithm is saved under between runs.
const DIFF_ALGORITHM_KEY: &str = "diff_algorithm";

pub(crate) struct App {
    view: TextView,
    files: [SideFile; 2],
    /// The review file comments are saved in.
    review: Option<PathBuf>,
    menu: MenuBar,
    theme: &'static str,
    diff_algorithm: DiffAlgorithm,
    save_message: Option<String>,
    started: Instant,
    startup_time: Option<Duration>,
}

impl App {
    pub(crate) fn new(
        mut view: TextView,
        files: [SideFile; 2],
        paths: [PathBuf; 2],
        review: Option<PathBuf>,
        started: Instant,
        cc: &eframe::CreationContext<'_>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        let theme = cc
            .storage
            .and_then(|storage| storage.get_string(THEME_KEY))
            .and_then(|name| Theme::named(&name))
            .unwrap_or_default();
        let theme_name = theme.name();
        let diff_algorithm = load_diff_algorithm(cc.storage);
        let menu = MenuBar::new(theme_name, diff_algorithm.into(), wake);
        Palette::new(&theme).apply(ctx);
        view.set_theme(theme);
        if diff_algorithm != DiffAlgorithm::default() {
            view.set_diff_algorithm(diff_algorithm);
            view.jump_to_first_change();
        }
        view.highlight_in_background(paths, ctx.clone());
        Self {
            view,
            files,
            review,
            menu,
            theme: theme_name,
            diff_algorithm,
            save_message: None,
            started,
            startup_time: None,
        }
    }
}

pub(crate) fn is_null(path: &Path) -> bool {
    path == Path::new("/dev/null")
}

pub(crate) fn load_files(
    files: &mut [SideFile; 2],
    algorithm: DiffAlgorithm,
) -> Result<SideBySide, FileLoadError> {
    let [left, right] = [read(&files[0].path), read(&files[1].path)];
    let bytes = match (left, right) {
        (Ok(left), Ok(right)) => [left, right],
        (Err(error), _) | (_, Err(error)) => return Err(error),
    };
    if bytes.iter().any(|bytes| is_binary(bytes)) {
        return Err(FileLoadError::Binary);
    }

    for (file, bytes) in files.iter_mut().zip(&bytes) {
        file.saveable = can_save(&file.path, bytes);
    }
    Ok(text_diff(bytes.each_ref().map(Vec::as_slice), algorithm))
}

fn read(path: &Path) -> Result<Vec<u8>, FileLoadError> {
    if is_null(path) {
        return Ok(Vec::new());
    }
    std::fs::read(path)
        .with_context(|| format!("reading {}", path.display()))
        .map_err(FileLoadError::Read)
}

fn can_save(path: &Path, bytes: &[u8]) -> bool {
    !is_null(path) && std::str::from_utf8(bytes).is_ok()
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|&b| b == 0)
}

fn text_diff([left, right]: [&[u8]; 2], algorithm: DiffAlgorithm) -> SideBySide {
    let buffer = |bytes| Buffer::new(&String::from_utf8_lossy(bytes));
    SideBySide::with_algorithm([buffer(left), buffer(right)], algorithm)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        for action in self.menu.ui(ui) {
            handle_menu_action(
                action,
                &ctx,
                &mut self.view,
                &mut self.files,
                &mut self.save_message,
                &mut self.theme,
                &mut self.diff_algorithm,
            );
        }
        for event in self.view.process_input(ui) {
            handle_view_event(
                event,
                &ctx,
                &mut self.files,
                &mut self.view,
                self.review.as_deref(),
                self.diff_algorithm,
                &mut self.save_message,
            );
        }
        let started = self.started;
        let startup_time = *self.startup_time.get_or_insert_with(|| started.elapsed());
        self.view
            .show_header(ui, [&self.files[0].label, &self.files[1].label]);
        show_status(
            ui,
            self.view.mode_label().as_deref(),
            self.save_message.as_deref(),
            startup_time,
            self.review.as_deref(),
        );
        if let Some(event) = self.view.show_diff(ui) {
            handle_view_event(
                event,
                &ctx,
                &mut self.files,
                &mut self.view,
                self.review.as_deref(),
                self.diff_algorithm,
                &mut self.save_message,
            );
        }
    }

    fn persist_egui_memory(&self) -> bool {
        // We use false here, because the scroll position will affect opening subsequent files.
        // Initial diff is on line 1 of file_a. We open a diff for file_b and
        // the first change is on line 400. When this data is stored file_b will scroll to line 400.
        // Without persisting file_b will appear to open at line 400.
        false
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        save_theme(storage, self.theme);
        save_diff_algorithm(storage, self.diff_algorithm);
    }
}

fn handle_view_event(
    event: ViewEvent,
    ctx: &egui::Context,
    files: &mut [SideFile; 2],
    view: &mut TextView,
    review: Option<&Path>,
    algorithm: DiffAlgorithm,
    save_message: &mut Option<String>,
) {
    match event {
        ViewEvent::Save => {
            handle_save_target(files, save_message, view.save_target());
            // The comments' lines may have moved with edits to the saved text.
            save_review(files, view, review, save_message);
        }
        ViewEvent::Reload => handle_reload(files, view, algorithm, save_message),
        ViewEvent::Yank(text) => ctx.copy_text(text),
        ViewEvent::CommentsChanged => save_review(files, view, review, save_message),
    }
}

/// Saves `view`'s comments in the `review` file, if there is one.
fn save_review(
    files: &[SideFile; 2],
    view: &TextView,
    review: Option<&Path>,
    save_message: &mut Option<String>,
) {
    let Some(review) = review else {
        return;
    };
    let paths = [files[0].label.as_path(), files[1].label.as_path()];
    if let Err(error) = review::save(review, paths, view.review_comments(paths)) {
        *save_message = Some(format!("couldn't save the review: {error:#}"));
    }
}

fn handle_menu_action(
    action: MenuAction,
    ctx: &egui::Context,
    view: &mut TextView,
    files: &mut [SideFile; 2],
    save_message: &mut Option<String>,
    selected_theme: &mut &'static str,
    selected_algorithm: &mut DiffAlgorithm,
) {
    match action {
        MenuAction::Save => handle_save_target(files, save_message, view.save_target()),
        MenuAction::Reload => handle_reload(files, view, *selected_algorithm, save_message),
        MenuAction::Undo => view.undo(1),
        MenuAction::Redo => view.redo(1),
        MenuAction::Theme(name) => {
            if let Some(theme) = Theme::named(&name) {
                *selected_theme = theme.name();
                Palette::new(&theme).apply(ctx);
                view.set_theme(theme);
            }
        }
        MenuAction::DiffAlgorithm(name) => {
            if let Ok(algorithm) = name.parse() {
                *selected_algorithm = algorithm;
                view.set_diff_algorithm(algorithm);
            }
        }
    }
}

fn handle_reload(
    files: &mut [SideFile; 2],
    view: &mut TextView,
    algorithm: DiffAlgorithm,
    save_message: &mut Option<String>,
) {
    match load_files(files, algorithm) {
        Ok(diff) => {
            view.reload(diff);
            *save_message = Some("reloaded".to_owned());
        }
        Err(FileLoadError::Read(error)) => {
            *save_message = Some(format!("couldn't reload: {error}"));
        }
        Err(FileLoadError::Binary) => {
            *save_message = Some("couldn't reload: binary files differ".to_owned());
        }
    }
}

fn handle_save_target(
    files: &[SideFile; 2],
    save_message: &mut Option<String>,
    target: Option<SaveTarget>,
) {
    let Some(target) = target else {
        return;
    };
    let file = &files[target.side];
    *save_message = Some(match file.saveable {
        false => format!("{} can't be saved", file.label.display()),
        true => match std::fs::write(&file.path, target.text) {
            Ok(()) => format!("saved {}", file.path.display()),
            Err(error) => format!("couldn't save {}: {error}", file.path.display()),
        },
    });
}

fn show_status(
    ui: &mut egui::Ui,
    mode_label: Option<&str>,
    save_message: Option<&str>,
    startup_time: Duration,
    review: Option<&Path>,
) {
    egui::Panel::bottom("status_bar").show(ui, |ui| {
        ui.horizontal(|ui| {
            if let Some(label) = mode_label {
                ui.strong(label);
            }
            if let Some(message) = save_message {
                ui.label(message);
            }
            ui.weak(format!("started in {} ms", startup_time.as_millis()));
            if let Some(review) = review {
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(right, |ui| ui.weak(format!("review: {}", review.display())));
            }
        });
    });
}

fn save_theme(storage: &mut dyn eframe::Storage, theme: &str) {
    storage.set_string(THEME_KEY, theme.to_owned());
}

fn save_diff_algorithm(storage: &mut dyn eframe::Storage, algorithm: DiffAlgorithm) {
    storage.set_string(DIFF_ALGORITHM_KEY, <&str>::from(algorithm).to_owned());
}

fn load_diff_algorithm(storage: Option<&dyn eframe::Storage>) -> DiffAlgorithm {
    storage
        .and_then(|storage| storage.get_string(DIFF_ALGORITHM_KEY))
        .and_then(|name| name.parse().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use diph_core::{Buffer, DiffAlgorithm, SideBySide, Theme};
    use eframe::egui;
    use egui_kittest::{Harness, kittest::Queryable as _};

    use crate::menu::MenuAction;
    use crate::palette::Palette;
    use crate::text_view::{SaveTarget, TextView, ViewEvent};

    use super::{
        DIFF_ALGORITHM_KEY, SideFile, can_save as is_saveable, handle_menu_action, handle_reload,
        handle_save_target, handle_view_event, is_binary as contains_nul, load_diff_algorithm,
        save_diff_algorithm, show_status,
    };

    fn test_view() -> TextView {
        TextView::new(
            SideBySide::new([Buffer::new("left\n"), Buffer::new("right\n")]),
            Vec::new(),
        )
    }

    fn test_files(right_path: Option<PathBuf>) -> [SideFile; 2] {
        let right_saveable = right_path.is_some();
        [
            SideFile {
                label: "left.rs".into(),
                path: "left.rs".into(),
                saveable: false,
            },
            SideFile {
                label: "right.rs".into(),
                path: right_path.unwrap_or_else(|| "right.rs".into()),
                saveable: right_saveable,
            },
        ]
    }

    #[test]
    fn dev_null_reads_as_empty_even_where_it_does_not_exist() {
        assert_eq!(super::read(Path::new("/dev/null")).unwrap(), b"");
    }

    #[yare::parameterized(
        nul_byte_within_the_first_8000_bytes = { b"text\0more".to_vec(), true },
        text_without_a_nul_byte = { "café\r\n".as_bytes().to_vec(), false },
        nul_byte_after_the_first_8000_bytes = { [vec![b'a'; 8000], vec![0]].concat(), false },
    )]
    fn is_binary(bytes: Vec<u8>, binary: bool) {
        assert_eq!(contains_nul(&bytes), binary);
    }

    #[yare::parameterized(
        a_file = { "a.txt", b"text\n", true },
        dev_null = { "/dev/null", b"", false },
        a_file_that_is_not_utf_8 = { "a.txt", b"caf\xe9\n", false },
    )]
    fn can_save(path: &str, bytes: &[u8], saveable: bool) {
        assert_eq!(is_saveable(Path::new(path), bytes), saveable);
    }

    #[test]
    fn theme_menu_action_updates_app_and_view_theme_state() {
        let mut view = test_view();
        let name = Theme::names()
            .find(|&name| name != Theme::default().name())
            .expect("there is more than one theme");
        let expected_background = Palette::new(&Theme::named(name).unwrap()).background;
        let ctx = egui::Context::default();
        let mut selected_theme = Theme::default().name();
        let mut selected_algorithm = DiffAlgorithm::default();

        let mut files = test_files(None);
        let mut save_message = None;
        handle_menu_action(
            MenuAction::Theme(name.to_owned()),
            &ctx,
            &mut view,
            &mut files,
            &mut save_message,
            &mut selected_theme,
            &mut selected_algorithm,
        );

        assert_eq!(selected_theme, name);
        let egui_theme = if expected_background.intensity() < 0.5 {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        assert_eq!(
            ctx.style_of(egui_theme).visuals.panel_fill,
            expected_background
        );
    }

    #[test]
    fn diff_algorithm_menu_action_updates_app_and_view_algorithm() {
        let mut view = test_view();
        let algorithm = DiffAlgorithm::Patience;
        let ctx = egui::Context::default();
        let mut selected_theme = Theme::default().name();
        let mut selected_algorithm = DiffAlgorithm::default();
        let mut files = test_files(None);
        let mut save_message = None;

        handle_menu_action(
            MenuAction::DiffAlgorithm(<&str>::from(algorithm).to_owned()),
            &ctx,
            &mut view,
            &mut files,
            &mut save_message,
            &mut selected_theme,
            &mut selected_algorithm,
        );

        assert_eq!(selected_algorithm, algorithm);
        assert_eq!(view.diff_algorithm(), algorithm);
    }

    #[test]
    fn status_bar_shows_mode_feedback_startup_time_and_review_file() {
        let mut harness = Harness::new_ui_state(
            |ui, ()| {
                show_status(
                    ui,
                    Some("-- INSERT --"),
                    Some("saved right.rs"),
                    Duration::from_millis(12),
                    Some(Path::new("review.json")),
                )
            },
            (),
        );

        harness.run();

        harness.get_by_label("-- INSERT --");
        harness.get_by_label("saved right.rs");
        harness.get_by_label("started in 12 ms");
        harness.get_by_label("review: review.json");
    }

    #[test]
    fn save_target_writes_the_requested_side() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("right.rs");
        let files = test_files(Some(file.clone()));
        let mut save_message = None;

        handle_save_target(
            &files,
            &mut save_message,
            Some(SaveTarget {
                side: 1,
                text: "edited right\n".to_owned(),
            }),
        );

        assert_eq!(std::fs::read_to_string(&file).unwrap(), "edited right\n");
        assert_eq!(save_message, Some(format!("saved {}", file.display())));
    }

    #[test]
    fn yank_event_copies_text_to_the_egui_clipboard() {
        let ctx = egui::Context::default();
        let mut files = test_files(None);
        let mut view = test_view();
        let mut save_message = None;

        handle_view_event(
            ViewEvent::Yank("copied text".to_owned()),
            &ctx,
            &mut files,
            &mut view,
            None,
            DiffAlgorithm::default(),
            &mut save_message,
        );

        assert_eq!(
            ctx.output(|output| output.commands.clone()),
            [egui::OutputCommand::CopyText("copied text".to_owned())]
        );
    }

    #[test]
    fn save_target_reports_an_unsavable_side() {
        let files = test_files(None);
        let mut save_message = None;

        handle_save_target(
            &files,
            &mut save_message,
            Some(SaveTarget {
                side: 1,
                text: "edited right\n".to_owned(),
            }),
        );

        assert_eq!(save_message.as_deref(), Some("right.rs can't be saved"));
    }

    #[test]
    fn save_target_reports_a_write_failure() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("missing/right.rs");
        let files = test_files(Some(file.clone()));
        let mut save_message = None;

        handle_save_target(
            &files,
            &mut save_message,
            Some(SaveTarget {
                side: 1,
                text: "edited right\n".to_owned(),
            }),
        );

        assert!(save_message.as_deref().is_some_and(|message| {
            message.starts_with(&format!("couldn't save {}:", file.display()))
        }));
    }

    #[test]
    fn menu_save_uses_the_app_save_handler() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("right.rs");
        let mut files = test_files(Some(file.clone()));
        let mut view = test_view();
        let mut save_message = None;
        let mut selected_theme = Theme::default().name();
        let mut selected_algorithm = DiffAlgorithm::default();

        handle_menu_action(
            MenuAction::Save,
            &egui::Context::default(),
            &mut view,
            &mut files,
            &mut save_message,
            &mut selected_theme,
            &mut selected_algorithm,
        );

        assert_eq!(std::fs::read_to_string(&file).unwrap(), "right\n");
        assert_eq!(save_message, Some(format!("saved {}", file.display())));
    }

    #[test]
    fn menu_reload_reads_the_source_files_into_the_view() {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join("left.rs");
        let right = dir.path().join("right.rs");
        std::fs::write(&left, "original left\n").unwrap();
        std::fs::write(&right, "original right\n").unwrap();
        let mut files = [
            SideFile {
                label: "left.rs".into(),
                path: left,
                saveable: false,
            },
            SideFile {
                label: "right.rs".into(),
                path: right.clone(),
                saveable: true,
            },
        ];
        let mut view = TextView::new(
            SideBySide::new([
                Buffer::new("original left\n"),
                Buffer::new("original right\n"),
            ]),
            Vec::new(),
        );
        std::fs::write(&files[0].path, "reloaded left\n").unwrap();
        std::fs::write(&files[1].path, "reloaded right\n").unwrap();
        let mut save_message = None;
        let mut selected_theme = Theme::default().name();
        let mut selected_algorithm = DiffAlgorithm::default();

        handle_menu_action(
            MenuAction::Reload,
            &egui::Context::default(),
            &mut view,
            &mut files,
            &mut save_message,
            &mut selected_theme,
            &mut selected_algorithm,
        );

        assert_eq!(view.save_target().unwrap().text, "reloaded right\n");
        assert_eq!(save_message.as_deref(), Some("reloaded"));
        assert!(files[0].saveable);
    }

    #[yare::parameterized(
        missing_source = { None, "couldn't reload:" },
        binary_source = { Some(b"binary\0data"), "couldn't reload: binary files differ" },
    )]
    fn menu_reload_errors_leave_the_open_diff_unchanged(
        right_contents: Option<&[u8]>,
        expected_message: &str,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join("left.rs");
        let right = dir.path().join("right.rs");
        std::fs::write(&left, "original left\n").unwrap();
        std::fs::write(&right, "original right\n").unwrap();
        let mut files = [
            SideFile {
                label: "left.rs".into(),
                path: left.clone(),
                saveable: true,
            },
            SideFile {
                label: "right.rs".into(),
                path: right.clone(),
                saveable: true,
            },
        ];
        let mut view = TextView::new(
            SideBySide::new([
                Buffer::new("original left\n"),
                Buffer::new("original right\n"),
            ]),
            Vec::new(),
        );
        std::fs::write(&files[0].path, "changed left\n").unwrap();
        match right_contents {
            Some(contents) => std::fs::write(&right, contents).unwrap(),
            None => std::fs::remove_file(&right).unwrap(),
        }
        let mut save_message = None;

        handle_reload(
            &mut files,
            &mut view,
            DiffAlgorithm::default(),
            &mut save_message,
        );

        assert_eq!(view.save_target().unwrap().text, "original right\n");
        assert!(
            save_message
                .as_deref()
                .is_some_and(|message| message.starts_with(expected_message))
        );
    }

    #[test]
    fn menu_reload_disables_saving_for_non_utf8_sources() {
        let dir = tempfile::tempdir().unwrap();
        let left = dir.path().join("left.rs");
        let right = dir.path().join("right.rs");
        std::fs::write(&left, "original left\n").unwrap();
        std::fs::write(&right, "original right\n").unwrap();
        let mut files = [
            SideFile {
                label: "left.rs".into(),
                path: left.clone(),
                saveable: true,
            },
            SideFile {
                label: "right.rs".into(),
                path: right.clone(),
                saveable: true,
            },
        ];
        let mut view = TextView::new(
            SideBySide::new([
                Buffer::new("original left\n"),
                Buffer::new("original right\n"),
            ]),
            Vec::new(),
        );
        std::fs::write(&files[1].path, b"reloaded \xff\n").unwrap();
        let mut save_message = None;

        handle_reload(
            &mut files,
            &mut view,
            DiffAlgorithm::default(),
            &mut save_message,
        );

        assert_eq!(view.save_target().unwrap().text, "reloaded \u{fffd}\n");
        assert!(!files[1].saveable);
    }

    struct MemoryStorage(std::collections::HashMap<String, String>);

    impl eframe::Storage for MemoryStorage {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }

        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }

        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }

        fn flush(&mut self) {}
    }

    #[test]
    fn diff_algorithm_round_trips_through_storage() {
        let mut storage = MemoryStorage(Default::default());
        save_diff_algorithm(&mut storage, DiffAlgorithm::Histogram);
        assert_eq!(
            storage.0.get(DIFF_ALGORITHM_KEY).map(String::as_str),
            Some("Histogram")
        );
        assert_eq!(
            load_diff_algorithm(Some(&storage)),
            DiffAlgorithm::Histogram
        );
    }

    #[test]
    fn unknown_stored_diff_algorithm_falls_back_to_default() {
        let mut storage = MemoryStorage(Default::default());
        storage
            .0
            .insert(DIFF_ALGORITHM_KEY.to_owned(), "Unknown".to_owned());
        assert_eq!(
            load_diff_algorithm(Some(&storage)),
            DiffAlgorithm::default()
        );
    }
}
