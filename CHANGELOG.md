# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `f`, `F`, `t`, and `T` to move to a character on the line.
- Delete with `f`, `F`, `t`, and `T`, as in `dfx`.
- `;` and `,` to repeat the last `f`, `F`, `t`, or `T`.

## [0.1.10] - 2026-12-06

### Added

- View menu has option to change the diff algorithm.
- `/` and `?` to search forward and backward for typed text.
- Matches of the last search are highlighted until `Escape`.

### Changed

- Change navigation only scrolls if the change is offscreen.

## [0.1.9] - 2026-11-29

### Added

- Word motions: `w` forward one word, `b` backward one word, `e` forward one
  word end.
- Delete operator: `dd` delete current line, `dw` delete to end of word, `diw`
  delete current word, `daw` delete word and surrounding whitespace.
- Undo and redo: `u` and `ctrl+r` to undo and redo edits.
- Edit menu with Undo and Redo, on `ctrl+z` and `ctrl+shift+z` (`cmd` on
  macOS).
- `*` and `#` to search for the word under the cursor, and `n` and `N` to
  repeat the search.

### Changed

- `}` and `{` move to the next and previous change, replacing `n` and `p`.
- `]r` and `[r` move to the next and previous review comment, replacing `]c` and
  `[c`.
- `r` opens up a review comment replacing `c`.

## [0.1.8] - 2026-11-23

### Changed

- Use toml for the review file format

### Fixed

- `n` not moving to the next diff/change when encountering a deleted section.

## [0.1.7] - 2026-11-22

### Added

- Copy changes form one side to another.
- `0` moves the cursor to the first character of the line.
- Ability to manually align sections.
- `ctrl+w ctrl+w` to toggle sides.

## [0.1.6] - 2026-11-18

### Added

- Cancel and Comment buttons under the review comment being written.

### Changed

- Enter saves a review comment, and Shift+Enter starts a new line in it.

## [0.1.5] - 2026-11-15

### Added

- `zt`, `zz`, and `zb` vim like navigation.
- File reload via menu or F5(windows or linux) or Cmd+r (mac)
- Ability to highlight text with v or V
- Ability to copy highlighted text with y
- Review comments: `c` opens a comment box under the selection, or under
  the cursor's line, and Ctrl+Enter (Cmd+Enter on macOS) saves it.
  `]c` and `[c` move to the next and previous comment.
- `--review <file>` saves review comments in a JSON file

## [0.1.4] - 2026-11-09

### Added

- View > Themes picks the color theme, which colors the syntax, the text,
  and the background, and is remembered between runs. On macOS the menu is
  in the system menu bar.
- Ctrl+f, Ctrl+d, Ctrl+b, Ctrl+u vim like navigation.

## [0.1.3] - 2026-11-08

### Added

- A cursor, placed by a click. h, j, k, and l or the arrow keys move it a
  character or a line, gg and G to the first and last line, and Ctrl+W h
  and Ctrl+W l to the left and right side. The view scrolls to keep it in
  sight, and stepping to a change moves it there. Movements support a count
  prefix. 10j would move 10 lines down.
- Insert mode, which i and a enter before and after the cursor and Escape
  leaves.
- Ctrl+S, or Cmd+S on macOS, saves the side with the cursor.

### Changed

- j and k move the cursor instead of scrolling the view
- ZZ closes the window instead of Escape

## [0.1.2] - 2026-11-06

### Changed

- The way the way the title bar is displayed

### Added

- Startup time in status bar
- j and k scroll down and up a line, gg and G to the top and bottom
- A change map beside the diff marks where the changes are and which rows
  are in view

## [0.1.1] - 2026-11-05

### Added

- two-face dependency for more syntax highlighting dependencies
- Add third party licenses to release archives
- Save and restore window size and position

## [0.1.0] - 2026-11-05

Initial release

[unreleased]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.10...HEAD
[0.1.10]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.10
[0.1.9]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.9
[0.1.8]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.8
[0.1.7]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.7
[0.1.6]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.6
[0.1.5]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.5
[0.1.4]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.4
[0.1.3]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.3
[0.1.2]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.2
[0.1.1]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.1
[0.1.0]: https://github.com/speedyleion/gh-difftool/releases/tag/v0.1.0
