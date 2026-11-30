//! Word boundaries, word motions, and word text objects.

use std::iter;
use std::ops::Range;

use diph_core::{Buffer, Position};

/// The class of character for Vim word boundaries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CharKind {
    Keyword,
    Punctuation,
    Whitespace,
}

/// The character class of `c`.
pub(crate) fn char_kind(c: char) -> CharKind {
    if c.is_alphanumeric() || c == '_' {
        CharKind::Keyword
    } else if c.is_whitespace() {
        CharKind::Whitespace
    } else {
        CharKind::Punctuation
    }
}

/// The character column range of the word or whitespace span under `column`
/// on `line`. None when `column` is past the line's characters.
pub(crate) fn inner_word_range(line: &str, column: usize) -> Option<Range<usize>> {
    let chars: Vec<char> = line.chars().collect();
    let (first, second) = chars.split_at_checked(column)?;
    let target = char_kind(*second.first()?);
    let start = first
        .iter()
        .rposition(|&c| char_kind(c) != target)
        .map_or(0, |idx| idx + 1);
    let end = second
        .iter()
        .position(|&c| char_kind(c) != target)
        .map_or(chars.len(), |idx| column + idx);
    Some(start..end)
}

/// The character column range of the span under `column` on `line` together
/// with the span after it when that span is of the other kind: a word with
/// its trailing whitespace, or whitespace with the word following it. None
/// when `column` is past the line's characters.
fn a_word_span(line: &str, column: usize) -> Option<Range<usize>> {
    let inner = inner_word_range(line, column)?;
    let is_whitespace_at = |column| {
        line.chars()
            .nth(column)
            .is_some_and(|c| char_kind(c) == CharKind::Whitespace)
    };
    let end = match inner_word_range(line, inner.end) {
        Some(next) if is_whitespace_at(column) != is_whitespace_at(inner.end) => next.end,
        _ => inner.end,
    };
    Some(inner.start..end)
}

/// The range of `count` inner words in `buffer`: the word or whitespace span
/// under `from` and the spans after it, continuing onto following lines,
/// where each empty line is a span. None when `count` is 0 or `from` is not
/// on a character.
pub(crate) fn inner_word_object(
    buffer: &Buffer,
    from: Position,
    count: usize,
) -> Option<Range<Position>> {
    word_object(buffer, from, count, inner_word_range, next_inner_word_end)
}

/// The range of `count` words in `buffer` from the one under `from`, each
/// with its trailing whitespace on its line, continuing onto following
/// lines, where a word after a line break also takes the line breaks and
/// whitespace before it. When the
/// last word has no trailing whitespace, also takes the whitespace before
/// the first word. When `from` is on whitespace, each word is the
/// whitespace and the word after it, and when no word follows the
/// whitespace, also takes the word before it. None when `count` is 0 or
/// `from` is not on a character.
pub(crate) fn a_word_object(
    buffer: &Buffer,
    from: Position,
    count: usize,
) -> Option<Range<Position>> {
    let range = word_object(buffer, from, count, a_word_span, next_a_word_end)?;
    let lines = buffer.lines();
    let start_chars: Vec<char> = lines.get(range.start.line)?.chars().collect();
    let (before, after) = start_chars.split_at_checked(range.start.column)?;
    let first_kind = char_kind(*after.first()?);
    let last_kind = range
        .end
        .column
        .checked_sub(1)
        .and_then(|column| lines.get(range.end.line)?.chars().nth(column))
        .map(char_kind);
    if last_kind.is_some_and(|kind| kind != first_kind) {
        return Some(range);
    }
    let leading_kind = match first_kind {
        CharKind::Whitespace => before.last().copied().map(char_kind),
        _ => Some(CharKind::Whitespace),
    };
    let leading = leading_kind.map_or(0, |kind| {
        before
            .iter()
            .rev()
            .take_while(|&&c| char_kind(c) == kind)
            .count()
    });
    let start = Position {
        line: range.start.line,
        column: range.start.column - leading,
    };
    Some(start..range.end)
}

/// The range of the span `span_at` finds under `from` in `buffer` and the
/// spans after it, up to `count` spans, where `next_end` gives the end of
/// the span starting at a position.
fn word_object(
    buffer: &Buffer,
    from: Position,
    count: usize,
    span_at: fn(&str, usize) -> Option<Range<usize>>,
    next_end: fn(&Buffer, Position) -> Option<Position>,
) -> Option<Range<Position>> {
    let lines = buffer.lines();
    let first = span_at(lines.get(from.line)?, from.column)?;
    let first_end = Position {
        line: from.line,
        column: first.end,
    };
    let end = iter::successors(Some(first_end), |&end| {
        next_end(buffer, next_span_start(lines, end)?)
    })
    .take(count)
    .last()?;
    // An empty line ends the range at the start of the line after it, so the
    // range takes the empty line.
    let ends_on_empty_line = lines.get(end.line).is_some_and(String::is_empty);
    let end = match ends_on_empty_line && end.line + 1 < lines.len() {
        true => Position {
            line: end.line + 1,
            column: 0,
        },
        false => end,
    };
    let start = Position {
        line: from.line,
        column: first.start,
    };
    Some(start..end)
}

/// Where the span after the one ending at `end` in `lines` starts: `end`
/// itself, or the start of the next line when `end` is at the end of its
/// line. None when no line follows.
fn next_span_start(lines: &[String], end: Position) -> Option<Position> {
    let line_len = lines.get(end.line)?.chars().count();
    match end.column < line_len {
        true => Some(end),
        false => (end.line + 1 < lines.len()).then_some(Position {
            line: end.line + 1,
            column: 0,
        }),
    }
}

/// The end of the word or whitespace span starting at `start` in `buffer`.
/// The end of an empty line's span is its start.
fn next_inner_word_end(buffer: &Buffer, start: Position) -> Option<Position> {
    let line = buffer.lines().get(start.line)?;
    let column = inner_word_range(line, start.column).map_or(0, |span| span.end);
    Some(Position { column, ..start })
}

/// The end of the word starting at `start` in `buffer` with its trailing
/// whitespace on the line, or when `start` is on whitespace or an empty
/// line, the end of the first word after it. None when no word follows.
fn next_a_word_end(buffer: &Buffer, start: Position) -> Option<Position> {
    let line = buffer.lines().get(start.line)?;
    let on_word = line
        .chars()
        .nth(start.column)
        .is_some_and(|c| char_kind(c) != CharKind::Whitespace);
    match on_word {
        true => {
            let span = a_word_span(line, start.column)?;
            Some(Position {
                column: span.end,
                ..start
            })
        }
        false => {
            let word = next_non_whitespace(buffer, start)?;
            let span = inner_word_range(buffer.lines().get(word.line)?, word.column)?;
            Some(Position {
                column: span.end,
                ..word
            })
        }
    }
}

/// The exclusive end of deleting `count` words forward from `from` in
/// `buffer`, as `dw` deletes them. Like the `w` motion, but when the last
/// word is the last on its line, the range ends at the end of that line
/// instead of at the next line's first word, as Vim's `:help w` describes
/// for `w` after an operator. When the last word is an empty line, ends at
/// the start of the line after it.
pub(crate) fn find_word_delete_end(buffer: &Buffer, from: Position, count: usize) -> Position {
    let lines = buffer.lines();
    if lines.is_empty() || count == 0 {
        return buffer.clamp(from);
    }
    let last_word = find_word_forward(buffer, from, count - 1);
    let line_chars: Vec<char> = lines
        .get(last_word.line)
        .map_or(Vec::new(), |l| l.chars().collect());
    match line_chars.is_empty() && last_word.line + 1 < lines.len() {
        true => Position {
            line: last_word.line + 1,
            column: 0,
        },
        false => Position {
            line: last_word.line,
            column: next_word_start_in_line(&line_chars, last_word.column),
        },
    }
}

/// The destination of moving forward `count` word starts from `from` in
/// `buffer`.
pub(crate) fn find_word_forward(buffer: &Buffer, from: Position, count: usize) -> Position {
    let from = buffer.clamp(from);
    iter::successors(Some(from), |&pos| {
        let next = step_word_forward(buffer, pos);
        (next != pos).then_some(next)
    })
    .take(count + 1)
    .last()
    .unwrap_or(from)
}

/// The destination of moving backward `count` word starts from `from` in
/// `buffer`.
pub(crate) fn find_word_backward(buffer: &Buffer, from: Position, count: usize) -> Position {
    let from = buffer.clamp(from);
    iter::successors(Some(from), |&pos| {
        let next = step_word_backward(buffer, pos);
        (next != pos).then_some(next)
    })
    .take(count + 1)
    .last()
    .unwrap_or(from)
}

/// The destination of moving forward to the end of `count` words from `from`
/// in `buffer`.
pub(crate) fn find_word_end(buffer: &Buffer, from: Position, count: usize) -> Position {
    let from = buffer.clamp(from);
    iter::successors(Some(from), |&pos| {
        let next = step_word_end(buffer, pos);
        (next != pos).then_some(next)
    })
    .take(count + 1)
    .last()
    .unwrap_or(from)
}

/// The column where the word after the one at `column` starts in
/// `line_chars`, or the line's length when no word follows it on the line.
/// When `column` is on whitespace, the column of the word after the
/// whitespace.
fn next_word_start_in_line(line_chars: &[char], column: usize) -> usize {
    let Some(rest) = line_chars.get(column..) else {
        return line_chars.len();
    };
    let word_len = match rest.first().copied().map(char_kind) {
        None | Some(CharKind::Whitespace) => 0,
        Some(kind) => rest.iter().take_while(|&&c| char_kind(c) == kind).count(),
    };
    let space_len = rest[word_len..]
        .iter()
        .take_while(|&&c| char_kind(c) == CharKind::Whitespace)
        .count();
    column + word_len + space_len
}

fn step_word_forward(buffer: &Buffer, pos: Position) -> Position {
    let lines = buffer.lines();
    if lines.is_empty() {
        return Position { line: 0, column: 0 };
    }

    let pos = buffer.clamp(pos);
    let line_chars: Vec<char> = lines[pos.line].chars().collect();
    let col = next_word_start_in_line(&line_chars, pos.column);

    if col < line_chars.len() {
        return Position {
            line: pos.line,
            column: col,
        };
    }

    next_line_first_word(buffer, pos.line + 1)
}

fn next_line_first_word(buffer: &Buffer, from_line: usize) -> Position {
    let lines = buffer.lines();
    for (line_idx, line) in lines.iter().enumerate().skip(from_line) {
        if line.is_empty() {
            return Position {
                line: line_idx,
                column: 0,
            };
        }
        if let Some(col) = line.chars().position(|c| !c.is_whitespace()) {
            return Position {
                line: line_idx,
                column: col,
            };
        }
    }
    buffer.clamp(Position {
        line: from_line,
        column: 0,
    })
}

fn step_word_end(buffer: &Buffer, pos: Position) -> Position {
    let lines = buffer.lines();
    if lines.is_empty() {
        return Position { line: 0, column: 0 };
    }

    let pos = buffer.clamp(pos);
    let Some(target) = next_non_whitespace(
        buffer,
        Position {
            line: pos.line,
            column: pos.column + 1,
        },
    ) else {
        return buffer.clamp(Position {
            line: lines.len(),
            column: 0,
        });
    };
    let chars: Vec<char> = lines[target.line].chars().collect();
    let target_kind = char_kind(chars[target.column]);
    let col = target.column
        + chars[target.column + 1..]
            .iter()
            .take_while(|&&c| char_kind(c) == target_kind)
            .count();

    Position {
        line: target.line,
        column: col,
    }
}

/// The column of the first non-whitespace character in `line` at or after
/// `start`, or None when there is none.
fn first_non_whitespace(line: &str, start: usize) -> Option<usize> {
    line.chars()
        .skip(start)
        .position(|c| !c.is_whitespace())
        .map(|i| start + i)
}

/// The position of the first non-whitespace character at or after `from`,
/// scanning forward across lines, or None when there is none.
fn next_non_whitespace(buffer: &Buffer, from: Position) -> Option<Position> {
    buffer
        .lines()
        .iter()
        .enumerate()
        .skip(from.line)
        .find_map(|(line_idx, line)| {
            let start = if line_idx == from.line {
                from.column
            } else {
                0
            };
            first_non_whitespace(line, start).map(|column| Position {
                line: line_idx,
                column,
            })
        })
}

fn step_word_backward(buffer: &Buffer, pos: Position) -> Position {
    let lines = buffer.lines();
    if lines.is_empty() {
        return Position { line: 0, column: 0 };
    }

    let pos = buffer.clamp(pos);
    let start_line = if pos.column == 0 {
        let Some(prev) = pos.line.checked_sub(1) else {
            return Position { line: 0, column: 0 };
        };
        prev
    } else {
        pos.line
    };

    (0..=start_line)
        .rev()
        .find_map(|line_idx| {
            let line = &lines[line_idx];
            if line_idx < pos.line && line.is_empty() {
                return Some(Position {
                    line: line_idx,
                    column: 0,
                });
            }
            let chars: Vec<char> = line.chars().collect();
            let search_end = if line_idx == pos.line {
                pos.column
            } else {
                chars.len()
            };
            let col = chars[..search_end]
                .iter()
                .rposition(|&c| !c.is_whitespace())?;
            let target_kind = char_kind(chars[col]);
            let column = chars[..=col]
                .iter()
                .rposition(|&c| char_kind(c) != target_kind)
                .map_or(0, |p| p + 1);
            Some(Position {
                line: line_idx,
                column,
            })
        })
        .unwrap_or(Position { line: 0, column: 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[yare::parameterized(
        alpha = { 'a', CharKind::Keyword },
        multibyte_alpha = { 'é', CharKind::Keyword },
        digit = { '9', CharKind::Keyword },
        underscore = { '_', CharKind::Keyword },
        space = { ' ', CharKind::Whitespace },
        tab = { '\t', CharKind::Whitespace },
        punctuation = { '.', CharKind::Punctuation },
        paren = { '(', CharKind::Punctuation },
    )]
    fn char_kind_classifies_characters(c: char, expected: CharKind) {
        assert_eq!(char_kind(c), expected);
    }

    #[yare::parameterized(
        word_start = { "hello world", 0, 0..5 },
        word_middle = { "hello world", 2, 0..5 },
        word_end = { "hello world", 4, 0..5 },
        second_word = { "hello world", 6, 6..11 },
        whitespace = { "hello   world", 6, 5..8 },
        punctuation = { "foo->bar", 3, 3..5 },
        single_char = { "a", 0, 0..1 },
        single_char_in_line = { "a + b", 2, 2..3 },
        multibyte = { "café ok", 3, 0..4 },
    )]
    fn inner_word_range_finds_boundaries(line: &str, col: usize, expected: Range<usize>) {
        assert_eq!(inner_word_range(line, col), Some(expected));
    }

    #[yare::parameterized(
        empty_line = { "", 0 },
        at_end_of_line = { "hello", 5 },
        past_end_of_line = { "hello", 10 },
    )]
    fn inner_word_range_out_of_bounds_is_none(line: &str, col: usize) {
        assert_eq!(inner_word_range(line, col), None);
    }

    #[yare::parameterized(
        trailing_whitespace = { "hello world", 0, 0..6 },
        trailing_multiple_spaces = { "hello   world", 2, 0..8 },
        no_trailing_uses_leading = { "hello world", 8, 5..11 },
        only_word_on_line = { "hello", 2, 0..5 },
        single_char = { "a", 0, 0..1 },
        punctuation_with_trailing = { "foo, bar", 3, 3..5 },
        whitespace_takes_following = { "hello world", 5, 5..11 },
        whitespace_before_punctuation_stops_at_kind_change = { "foo (bar)", 3, 3..5 },
        trailing_whitespace_only_uses_preceding_word = { "foo   ", 4, 0..6 },
        whitespace_only_line = { "   ", 1, 0..3 },
        stops_on_kind_change = { "fn foo(arg: type)", 3, 2..6 },
        multibyte = { "café ok", 3, 0..5 },
    )]
    fn a_word_object_includes_surrounding_whitespace(
        line: &str,
        col: usize,
        expected: Range<usize>,
    ) {
        let from = Position {
            line: 0,
            column: col,
        };
        let range = a_word_object(&Buffer::new(line), from, 1);
        assert_eq!(
            range.map(|range| range.start.column..range.end.column),
            Some(expected)
        );
    }

    #[yare::parameterized(
        empty_line = { "", 0 },
        at_end_of_line = { "hello", 5 },
        past_end_of_line = { "hello", 10 },
    )]
    fn a_word_object_out_of_bounds_is_none(line: &str, col: usize) {
        let from = Position {
            line: 0,
            column: col,
        };
        assert_eq!(a_word_object(&Buffer::new(line), from, 1), None);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 2 }, 0, Position { line: 0, column: 2 } },
        to_next_word = { "one two three", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 4 } },
        from_word_middle = { "one two three", Position { line: 0, column: 1 }, 1, Position { line: 0, column: 4 } },
        with_count = { "one two three", Position { line: 0, column: 0 }, 2, Position { line: 0, column: 8 } },
        count_exceeds_words = { "one two three", Position { line: 0, column: 0 }, 3, Position { line: 0, column: 12 } },
        count_exceeds_words_more = { "one two three", Position { line: 0, column: 0 }, 4, Position { line: 0, column: 12 } },
        across_punctuation = { "foo(bar)", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 3 } },
        from_punctuation = { "foo(bar)", Position { line: 0, column: 3 }, 1, Position { line: 0, column: 4 } },
        across_lines = { "one\ntwo\n", Position { line: 0, column: 0 }, 1, Position { line: 1, column: 0 } },
        across_empty_line = { "one\n\ntwo\n", Position { line: 0, column: 0 }, 1, Position { line: 1, column: 0 } },
        whitespace_only_buffer = { "   ", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 2 } },
        trailing_whitespace_on_last_line = { "one   ", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 5 } },
        trailing_empty_line = { "one\n\n", Position { line: 0, column: 0 }, 2, Position { line: 1, column: 0 } },
        out_of_bounds_position = { "one two", Position { line: 5, column: 9 }, 1, Position { line: 0, column: 6 } },
        multibyte = { "café naïve", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 5 } },
    )]
    fn word_forward_moves_to_next_start(
        text: &str,
        from: Position,
        count: usize,
        expected: Position,
    ) {
        let buffer = Buffer::new(text);
        assert_eq!(find_word_forward(&buffer, from, count), expected);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 4 }, 0, Position { line: 0, column: 4 } },
        to_prev_word = { "one two three", Position { line: 0, column: 4 }, 1, Position { line: 0, column: 0 } },
        to_prev_word_with_high_count = { "one two three", Position { line: 0, column: 4 }, 8, Position { line: 0, column: 0 } },
        from_word_middle = { "one two three", Position { line: 0, column: 6 }, 1, Position { line: 0, column: 4 } },
        with_count = { "one two three", Position { line: 0, column: 8 }, 2, Position { line: 0, column: 0 } },
        across_punctuation = { "foo(bar)", Position { line: 0, column: 4 }, 1, Position { line: 0, column: 3 } },
        across_lines = { "one\ntwo\n", Position { line: 1, column: 0 }, 1, Position { line: 0, column: 0 } },
        at_buffer_start = { "one", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        whitespace_only_buffer = { "   ", Position { line: 0, column: 2 }, 1, Position { line: 0, column: 0 } },
        leading_whitespace_on_first_line = { "   foo", Position { line: 0, column: 3 }, 1, Position { line: 0, column: 0 } },
        across_leading_whitespace_to_prev_line = { "one\n  two", Position { line: 1, column: 2 }, 1, Position { line: 0, column: 0 } },
        across_whitespace_only_line = { "one\n   \ntwo", Position { line: 2, column: 0 }, 1, Position { line: 0, column: 0 } },
        across_empty_line = { "one\n\ntwo", Position { line: 2, column: 0 }, 1, Position { line: 1, column: 0 } },
        whitespace_only_line_before_word = { "   \nfoo", Position { line: 1, column: 0 }, 1, Position { line: 0, column: 0 } },
        out_of_bounds_position = { "one two", Position { line: 5, column: 9 }, 1, Position { line: 0, column: 4 } },
        multibyte = { "café naïve", Position { line: 0, column: 5 }, 1, Position { line: 0, column: 0 } },
    )]
    fn word_backward_moves_to_prev_start(
        text: &str,
        from: Position,
        count: usize,
        expected: Position,
    ) {
        let buffer = Buffer::new(text);
        assert_eq!(find_word_backward(&buffer, from, count), expected);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 0 }, 0, Position { line: 0, column: 0 } },
        single_char_buffer = { "a", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        to_word_end = { "one two three", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 2 } },
        from_word_end = { "one two three", Position { line: 0, column: 2 }, 1, Position { line: 0, column: 6 } },
        with_count = { "one two three", Position { line: 0, column: 0 }, 2, Position { line: 0, column: 6 } },
        count_exceeds_buffer = { "one two three", Position { line: 0, column: 0 }, 4, Position { line: 0, column: 12 } },
        punctuation_end = { "foo(bar)", Position { line: 0, column: 2 }, 1, Position { line: 0, column: 3 } },
        across_lines = { "one\ntwo\n", Position { line: 0, column: 2 }, 1, Position { line: 1, column: 2 } },
        whitespace_only_buffer = { "   ", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 2 } },
        trailing_whitespace = { "foo   ", Position { line: 0, column: 2 }, 1, Position { line: 0, column: 5 } },
        trailing_empty_line = { "foo\n\n", Position { line: 0, column: 2 }, 1, Position { line: 1, column: 0 } },
        out_of_bounds_position = { "one two", Position { line: 5, column: 9 }, 1, Position { line: 0, column: 6 } },
        multibyte = { "café naïve", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 3 } },
    )]
    fn word_end_moves_to_word_end(text: &str, from: Position, count: usize, expected: Position) {
        let buffer = Buffer::new(text);
        assert_eq!(find_word_end(&buffer, from, count), expected);
    }
    #[yare::parameterized(
        next_word = { "one two three", Position { line: 0, column: 0 }, Position { line: 0, column: 4 } },
        next_word_at_end = { "one two three", Position { line: 0, column: 2 }, Position { line: 0, column: 4 } },
        next_word_on_space = { "one two three", Position { line: 0, column: 3 }, Position { line: 0, column: 4 } },
        to_last_word = { "one two three", Position { line: 0, column: 6 }, Position { line: 0, column: 8 } },
        space_before_last_word = { "one two three", Position { line: 0, column: 6 }, Position { line: 0, column: 8 } },
        on_last_word = { "one two three", Position { line: 0, column: 8 }, Position { line: 0, column: 12 } },
        at_end_of_buffer = { "one two three", Position { line: 0, column: 12 }, Position { line: 0, column: 12 } },
        punctuation = { "foo(bar)", Position { line: 0, column: 2 }, Position { line: 0, column: 3 } },
        across_lines = { "one\ntwo\n", Position { line: 0, column: 2 }, Position { line: 1, column: 0 } },
    )]
    fn step_word_forward_moves_to_next_or_last_word(
        text: &str,
        from: Position,
        expected: Position,
    ) {
        let buffer = Buffer::new(text);
        assert_eq!(step_word_forward(&buffer, from), expected);
    }

    #[yare::parameterized(
        empty_buffer = { "", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 0 } },
        count_zero = { "one two", Position { line: 0, column: 0 }, 0, Position { line: 0, column: 0 } },
        mid_line_word = { "one two three", Position { line: 0, column: 0 }, 1, Position { line: 0, column: 4 } },
        last_word_of_buffer = { "one two", Position { line: 0, column: 4 }, 1, Position { line: 0, column: 7 } },
        last_word_before_newline = { "one two\nthree", Position { line: 0, column: 4 }, 1, Position { line: 0, column: 7 } },
        two_words_ending_at_newline = { "one two\nthree", Position { line: 0, column: 0 }, 2, Position { line: 0, column: 7 } },
        three_words_across_newline = { "one two\nthree four", Position { line: 0, column: 0 }, 3, Position { line: 1, column: 6 } },
        from_whitespace = { "one   two", Position { line: 0, column: 3 }, 1, Position { line: 0, column: 6 } },
        on_empty_line_ends_at_next_line = { "one\n\ntwo", Position { line: 1, column: 0 }, 1, Position { line: 2, column: 0 } },
        on_last_empty_line = { "one\n\n", Position { line: 1, column: 0 }, 1, Position { line: 1, column: 0 } },
        count_exceeds_buffer = { "one two", Position { line: 0, column: 0 }, 9, Position { line: 0, column: 7 } },
        multibyte = { "café naïve", Position { line: 0, column: 5 }, 1, Position { line: 0, column: 10 } },
    )]
    fn word_delete_end_stops_at_line_end_on_final_word(
        text: &str,
        from: Position,
        count: usize,
        expected: Position,
    ) {
        let buffer = Buffer::new(text);
        assert_eq!(find_word_delete_end(&buffer, from, count), expected);
    }

    #[yare::parameterized(
        empty_line = { "one\n\ntwo", Position { line: 1, column: 0 }, 1, None },
        count_zero = { "one two", Position { line: 0, column: 0 }, 0, None },
        out_of_bounds = { "one", Position { line: 0, column: 5 }, 1, None },
        single_word = { "one two", Position { line: 0, column: 0 }, 1, Some(Position { line: 0, column: 0 }..Position { line: 0, column: 3 }) },
        word_and_whitespace = { "one two", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 0, column: 4 }) },
        last_span_on_line = { "one two", Position { line: 0, column: 4 }, 1, Some(Position { line: 0, column: 4 }..Position { line: 0, column: 7 }) },
        onto_next_line = { "one\ntwo three", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 1, column: 3 }) },
        onto_indent_of_next_line = { "one\n  two", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 1, column: 2 }) },
        ending_on_empty_line_takes_it = { "one\n\ntwo", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 2, column: 0 }) },
        past_empty_line = { "one\n\ntwo", Position { line: 0, column: 0 }, 3, Some(Position { line: 0, column: 0 }..Position { line: 2, column: 3 }) },
        count_past_end_of_buffer = { "one two", Position { line: 0, column: 0 }, 9, Some(Position { line: 0, column: 0 }..Position { line: 0, column: 7 }) },
        multibyte = { "café naïve\nok", Position { line: 0, column: 5 }, 2, Some(Position { line: 0, column: 5 }..Position { line: 1, column: 2 }) },
    )]
    fn inner_word_object_counts_spans_across_lines(
        text: &str,
        from: Position,
        count: usize,
        expected: Option<Range<Position>>,
    ) {
        let buffer = Buffer::new(text);
        assert_eq!(inner_word_object(&buffer, from, count), expected);
    }

    #[yare::parameterized(
        count_zero = { "one two", Position { line: 0, column: 0 }, 0, None },
        two_words = { "one two three", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 0, column: 8 }) },
        last_word_takes_whitespace_before_first = { "one two three", Position { line: 0, column: 4 }, 2, Some(Position { line: 0, column: 3 }..Position { line: 0, column: 13 }) },
        onto_next_line_keeps_trailing_whitespace = { "one two\nthree four", Position { line: 0, column: 4 }, 2, Some(Position { line: 0, column: 4 }..Position { line: 1, column: 6 }) },
        last_word_on_next_line_takes_whitespace_before_first = { "one two\nthree", Position { line: 0, column: 4 }, 2, Some(Position { line: 0, column: 3 }..Position { line: 1, column: 5 }) },
        across_blank_lines_to_next_word = { "one two\n\n  \nthree four", Position { line: 0, column: 4 }, 2, Some(Position { line: 0, column: 3 }..Position { line: 3, column: 5 }) },
        next_line_word_takes_its_trailing_whitespace = { "one  \nthree four", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 1, column: 6 }) },
        no_word_after_blank_lines_stops = { "one two\n\n", Position { line: 0, column: 4 }, 2, Some(Position { line: 0, column: 3 }..Position { line: 0, column: 7 }) },
        from_whitespace = { "one two three", Position { line: 0, column: 3 }, 2, Some(Position { line: 0, column: 3 }..Position { line: 0, column: 13 }) },
        count_past_end_of_buffer = { "one two", Position { line: 0, column: 0 }, 9, Some(Position { line: 0, column: 0 }..Position { line: 0, column: 7 }) },
        multibyte = { "café naïve ok", Position { line: 0, column: 0 }, 2, Some(Position { line: 0, column: 0 }..Position { line: 0, column: 11 }) },
    )]
    fn a_word_object_counts_words_across_lines(
        text: &str,
        from: Position,
        count: usize,
        expected: Option<Range<Position>>,
    ) {
        let buffer = Buffer::new(text);
        assert_eq!(a_word_object(&buffer, from, count), expected);
    }
}
