//! The cursor: a character in a buffer.

use diph_core::{Buffer, Position};

use crate::keymap::FindChar;
use crate::search::Direction;
use crate::word::{find_word_backward, find_word_end, find_word_forward};

/// A cursor on a character of a buffer, which each call names. It keeps
/// its column across lines too short to reach it. In a buffer without
/// lines it stays at the start.
#[derive(Default)]
pub struct Cursor {
    line: usize,
    /// The column to show on lines long enough to reach it.
    column: usize,
    /// Whether the cursor sits between characters, before the one at its
    /// column, instead of on that character. Between characters it can
    /// also sit after a line's last character.
    between_characters: bool,
}

impl Cursor {
    /// Where the cursor is in `buffer`, with its column limited to the
    /// line's last column.
    pub fn position(&self, buffer: &Buffer) -> Position {
        Position {
            line: self.line,
            column: self.column.min(self.last_column(buffer)),
        }
    }

    /// Moves to `position` in `buffer`, stopping at its last line and the
    /// last column of the line.
    pub fn set(&mut self, buffer: &Buffer, position: Position) {
        self.go_to_line(buffer, position.line);
        self.column = position.column.min(self.last_column(buffer));
    }

    /// Keeps the cursor within the lines and columns of `buffer`.
    pub fn clamp(&mut self, buffer: &Buffer) {
        self.go_to_line(buffer, self.line);
        self.column = self.column.min(self.last_column(buffer));
    }

    /// Places the cursor between characters or on one, at the column it
    /// shows.
    pub fn set_between_characters(&mut self, buffer: &Buffer, between: bool) {
        self.set(buffer, self.position(buffer));
        self.between_characters = between;
    }

    /// Moves `delta` characters right or left, stopping at either end of
    /// the line.
    pub fn move_column(&mut self, buffer: &Buffer, delta: isize) {
        let column = self.position(buffer).column.saturating_add_signed(delta);
        self.column = column.min(self.last_column(buffer));
    }

    /// Moves `delta` lines down or up, stopping at the first and last line.
    pub fn move_line(&mut self, buffer: &Buffer, delta: isize) {
        self.go_to_line(buffer, self.line.saturating_add_signed(delta));
    }

    /// Moves to `line`, or to the last line when `line` is past it.
    pub fn go_to_line(&mut self, buffer: &Buffer, line: usize) {
        self.line = line.min(buffer.lines().len().saturating_sub(1));
    }

    /// Moves to the first non-whitespace character on the current line.
    pub fn go_to_line_start(&mut self, buffer: &Buffer) {
        let Some(line) = buffer.lines().get(self.line) else {
            return;
        };
        let column = line
            .chars()
            .position(|character| !character.is_whitespace())
            .unwrap_or(0);
        self.set(
            buffer,
            Position {
                line: self.line,
                column,
            },
        );
    }

    /// Moves past the last character on the current line.
    pub fn go_to_line_end(&mut self, buffer: &Buffer) {
        self.set(
            buffer,
            Position {
                line: self.line,
                column: usize::MAX,
            },
        );
    }

    /// Moves forward `count` word starts in `buffer`.
    pub fn move_word_forward(&mut self, buffer: &Buffer, count: usize) {
        let dest = find_word_forward(buffer, self.position(buffer), count);
        self.set(buffer, dest);
    }

    /// Moves backward `count` word starts in `buffer`.
    pub fn move_word_backward(&mut self, buffer: &Buffer, count: usize) {
        let dest = find_word_backward(buffer, self.position(buffer), count);
        self.set(buffer, dest);
    }

    /// Moves forward to the end of `count` words in `buffer`.
    pub fn move_word_end(&mut self, buffer: &Buffer, count: usize) {
        let dest = find_word_end(buffer, self.position(buffer), count);
        self.set(buffer, dest);
    }

    /// Moves to where `find` finds the `count`th `target` on the line, or
    /// stays when the line has fewer.
    pub fn find_char(&mut self, buffer: &Buffer, find: FindChar, target: char, count: usize) {
        if let Some(dest) = find_char(buffer, self.position(buffer), find, target, count) {
            self.set(buffer, dest);
        }
    }

    /// The last column the cursor can take on its line in `buffer`.
    fn last_column(&self, buffer: &Buffer) -> usize {
        let chars = buffer
            .lines()
            .get(self.line)
            .map_or(0, |l| l.chars().count());
        if self.between_characters {
            chars
        } else {
            chars.saturating_sub(1)
        }
    }
}

/// Where `find` stops at the `count`th `target` after or before `pos` on
/// its line in `buffer`. None when the line has fewer than `count` of them
/// in that direction.
pub fn find_char(
    buffer: &Buffer,
    pos: Position,
    find: FindChar,
    target: char,
    count: usize,
) -> Option<Position> {
    let line = buffer.lines().get(pos.line)?;
    let columns: Vec<usize> = (line.chars().enumerate())
        .filter(|&(_, c)| c == target)
        .map(|(column, _)| column)
        .collect();
    let nth = count.checked_sub(1)?;
    let (column, till_step) = match find.direction {
        Direction::Forward => (columns.iter().filter(|&&c| c > pos.column).nth(nth)?, -1),
        Direction::Backward => (
            columns.iter().rev().filter(|&&c| c < pos.column).nth(nth)?,
            1,
        ),
    };
    let column = match find.till {
        true => column.saturating_add_signed(till_step),
        false => *column,
    };
    Some(Position { column, ..pos })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A buffer of `text`, and a cursor on it moved to `start`.
    fn cursor_at(text: &str, start: Position) -> (Cursor, Buffer) {
        let buffer = Buffer::new(text);
        let mut cursor = Cursor::default();
        cursor.set(&buffer, start);
        (cursor, buffer)
    }

    #[test]
    fn set_stops_at_the_last_line() {
        let (cursor, buffer) = cursor_at("hello\nab\n", Position { line: 9, column: 0 });
        assert_eq!(cursor.position(&buffer), Position { line: 1, column: 0 });
    }

    #[test]
    fn set_keeps_a_column_past_the_end_as_the_last_character() {
        let (mut cursor, buffer) = cursor_at("hello\nab\n", Position { line: 1, column: 9 });
        cursor.move_line(&buffer, -1);
        assert_eq!(cursor.position(&buffer).column, 1);
    }

    #[test]
    fn stays_at_the_start_of_a_buffer_without_lines() {
        let (mut cursor, buffer) = cursor_at("", Position { line: 0, column: 0 });
        cursor.move_line(&buffer, 1);
        cursor.move_column(&buffer, 1);
        assert_eq!(cursor.position(&buffer), Position { line: 0, column: 0 });
    }

    #[yare::parameterized(
        right_moves_a_character = { 1, 3 },
        left_moves_a_character = { -1, 1 },
        right_stops_at_the_last_character = { 9, 4 },
        left_stops_at_the_first_character = { -9, 0 },
    )]
    fn move_column(delta: isize, column: usize) {
        let (mut cursor, buffer) = cursor_at("hello\n", Position { line: 0, column: 2 });
        cursor.move_column(&buffer, delta);
        assert_eq!(cursor.position(&buffer).column, column);
    }

    #[yare::parameterized(
        down_moves_a_line = { 1, 2 },
        up_moves_a_line = { -1, 0 },
        down_stops_at_the_last_line = { 9, 3 },
        up_stops_at_the_first_line = { -9, 0 },
    )]
    fn move_line(delta: isize, line: usize) {
        let (mut cursor, buffer) = cursor_at("a\nb\nc\nd\n", Position { line: 1, column: 0 });
        cursor.move_line(&buffer, delta);
        assert_eq!(cursor.position(&buffer).line, line);
    }

    #[yare::parameterized(
        a_shorter_line_shows_its_last_character = { 1, 1 },
        an_empty_line_shows_the_first_column = { 2, 0 },
        a_long_enough_line_gets_the_column_back = { 3, 4 },
    )]
    fn the_column_is_kept_across_lines(delta: isize, column: usize) {
        let text = "hello\nab\n\nworld\n";
        let (mut cursor, buffer) = cursor_at(text, Position { line: 0, column: 4 });
        cursor.move_line(&buffer, delta);
        assert_eq!(cursor.position(&buffer).column, column);
    }

    #[test]
    fn moving_on_a_short_line_starts_from_the_column_shown() {
        let (mut cursor, buffer) = cursor_at("hello\nab\n", Position { line: 0, column: 4 });
        cursor.move_line(&buffer, 1);
        cursor.move_column(&buffer, -1);
        assert_eq!(cursor.position(&buffer).column, 0);
    }

    #[yare::parameterized(
        on_the_last_character = { "hello\n", 0, 4 },
        on_a_line_shorter_than_its_column = { "hello\nab\n", 1, 1 },
    )]
    fn placing_between_characters_keeps_the_column_shown(text: &str, delta: isize, column: usize) {
        let (mut cursor, buffer) = cursor_at(text, Position { line: 0, column: 4 });
        cursor.move_line(&buffer, delta);
        cursor.set_between_characters(&buffer, true);
        assert_eq!(cursor.position(&buffer).column, column);
    }

    #[test]
    fn between_characters_it_moves_past_the_last_one() {
        let (mut cursor, buffer) = cursor_at("hello\n", Position { line: 0, column: 4 });
        cursor.set_between_characters(&buffer, true);
        cursor.move_column(&buffer, 1);
        assert_eq!(cursor.position(&buffer).column, 5);
    }

    #[test]
    fn placed_on_a_character_from_past_the_last_it_moves_onto_the_last() {
        let (mut cursor, buffer) = cursor_at("hello\n", Position { line: 0, column: 4 });
        cursor.set_between_characters(&buffer, true);
        cursor.move_column(&buffer, 1);
        cursor.set_between_characters(&buffer, false);
        assert_eq!(cursor.position(&buffer).column, 4);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 0 }, 0, Position { line: 0, column: 0 } },
        next_word = { "one two three", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 4 } },
        across_lines_with_count = { "one\ntwo three", Position { line: 0, column: 0 }, 2, Position { line: 1, column: 4 } },
        past_end = { "one two", Position { line: 0, column: 0 }, 9, Position { line: 0, column: 6 } },
    )]
    fn move_word_forward(text: &str, start: Position, count: usize, expected: Position) {
        let (mut cursor, buffer) = cursor_at(text, start);
        cursor.move_word_forward(&buffer, count);
        assert_eq!(cursor.position(&buffer), expected);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 4 }, 0, Position { line: 0, column: 4 } },
        prev_word = { "one two three", Position { line: 0, column: 8 }, 1, Position { line: 0, column: 4 } },
        across_lines_with_count = { "one\ntwo three", Position { line: 1, column: 4 }, 2, Position { line: 0, column: 0 } },
        past_start = { "one two", Position { line: 0, column: 4 }, 9, Position { line: 0, column: 0 } },
    )]
    fn move_word_backward(text: &str, start: Position, count: usize, expected: Position) {
        let (mut cursor, buffer) = cursor_at(text, start);
        cursor.move_word_backward(&buffer, count);
        assert_eq!(cursor.position(&buffer), expected);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 0 }, 0, Position { line: 0, column: 0 } },
        word_end = { "one two three", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 2 } },
        across_lines_with_count = { "one\ntwo three", Position { line: 0, column: 0 }, 2, Position { line: 1, column: 2 } },
        past_end = { "one two", Position { line: 0, column: 0 }, 9, Position { line: 0, column: 6 } },
    )]
    fn move_word_end(text: &str, start: Position, count: usize, expected: Position) {
        let (mut cursor, buffer) = cursor_at(text, start);
        cursor.move_word_end(&buffer, count);
        assert_eq!(cursor.position(&buffer), expected);
    }

    #[yare::parameterized(
        f_moves_onto_the_next_match = { Direction::Forward, false, 1, 1, Some(3) },
        f_with_a_count_skips_matches = { Direction::Forward, false, 1, 2, Some(5) },
        f_past_the_last_match_finds_none = { Direction::Forward, false, 1, 4, None },
        f_skips_the_match_under_the_cursor = { Direction::Forward, false, 3, 1, Some(5) },
        t_stops_before_the_match = { Direction::Forward, true, 1, 1, Some(2) },
        t_before_an_adjacent_match_stays = { Direction::Forward, true, 2, 1, Some(2) },
        shift_f_moves_onto_the_previous_match = { Direction::Backward, false, 5, 1, Some(3) },
        shift_f_with_a_count_skips_matches = { Direction::Backward, false, 5, 2, Some(0) },
        shift_f_from_the_first_column_finds_none = { Direction::Backward, false, 0, 1, None },
        shift_t_stops_after_the_match = { Direction::Backward, true, 5, 1, Some(4) },
        a_count_of_zero_finds_none = { Direction::Forward, false, 1, 0, None },
        columns_count_characters = { Direction::Forward, false, 0, 3, Some(7) },
    )]
    fn find_char_on_the_line(
        direction: Direction,
        till: bool,
        column: usize,
        count: usize,
        found: Option<usize>,
    ) {
        let buffer = Buffer::new("éa.éxé.é\nxé\n");
        let find = FindChar { direction, till };
        let pos = Position { line: 0, column };
        let found_column = find_char(&buffer, pos, find, 'é', count).map(|p| p.column);
        assert_eq!(found_column, found);
    }

    #[test]
    fn find_char_in_a_buffer_without_lines_finds_none() {
        let find = FindChar {
            direction: Direction::Forward,
            till: false,
        };
        let pos = Position { line: 0, column: 0 };
        assert_eq!(find_char(&Buffer::new(""), pos, find, 'a', 1), None);
    }
}
