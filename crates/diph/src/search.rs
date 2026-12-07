//! Finding text in a buffer.

use std::ops::Range;

use diph_core::{Buffer, Position};
use itertools::Either;

use crate::word::{CharKind, char_kind, inner_word_range};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Direction {
    Forward,
    Backward,
}

impl Direction {
    pub(crate) fn reversed(self) -> Self {
        match self {
            Direction::Forward => Direction::Backward,
            Direction::Backward => Direction::Forward,
        }
    }
}

/// Text to search for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pattern {
    pub(crate) text: String,
    /// Whether a match must not have a keyword character just before or
    /// after it.
    pub(crate) whole_word: bool,
}

/// A search and the direction it moves in.
pub(crate) struct Search {
    pub(crate) pattern: Pattern,
    pub(crate) direction: Direction,
}

/// A pattern, and it's starting column, for the word under or after `column` on `line`.
/// Searches first for the next Keyword, then falls back to trailing Punctuation.
/// Returns None if no text on line after cursor.
pub(crate) fn word_pattern(line: &str, column: usize) -> Option<(usize, Pattern)> {
    let chars: Vec<char> = line.chars().collect();
    let after = chars.get(column..)?;
    let (kind, offset) = [CharKind::Keyword, CharKind::Punctuation]
        .into_iter()
        .find_map(|kind| Some((kind, after.iter().position(|&c| char_kind(c) == kind)?)))?;
    let range = inner_word_range(line, column + offset)?;
    let pattern = Pattern {
        text: chars.get(range.clone())?.iter().collect(),
        whole_word: kind == CharKind::Keyword,
    };
    Some((range.start, pattern))
}

/// The start of the `count`th match of `pattern` in `buffer` after `from`
/// in `direction`.
/// Search will wrap around.
/// Matches on a line don't overlap.
pub(crate) fn find(
    buffer: &Buffer,
    from: Position,
    pattern: &Pattern,
    direction: Direction,
    count: usize,
) -> Option<Position> {
    let steps = count.checked_sub(1)?;
    let lines = buffer.lines().iter().enumerate();
    let matches = match direction {
        Direction::Forward => Either::Left(
            positions(lines.clone().skip(from.line), pattern, direction)
                .filter(move |&found| found > from)
                .chain(
                    positions(lines.take(from.line + 1), pattern, direction)
                        .filter(move |&found| found <= from),
                ),
        ),
        Direction::Backward => Either::Right(
            positions(lines.clone().take(from.line + 1).rev(), pattern, direction)
                .filter(move |&found| found < from)
                .chain(
                    positions(lines.skip(from.line).rev(), pattern, direction)
                        .filter(move |&found| found >= from),
                ),
        ),
    };
    // Keeps up to `count` matches from one pass: the last is the answer,
    // or, with fewer, they are every match to wrap around in.
    let found: Vec<Position> = matches.take(count).collect();
    found.get(steps.checked_rem(found.len())?).copied()
}

/// The starts of the matches of `pattern` on `lines`, each a line's index
/// and text, in `direction` along each line.
fn positions<'a>(
    lines: impl Iterator<Item = (usize, &'a String)> + Clone + 'a,
    pattern: &'a Pattern,
    direction: Direction,
) -> impl Iterator<Item = Position> + Clone + 'a {
    lines.flat_map(move |(line, text)| {
        line_matches(text, pattern, direction).map(move |column| Position { line, column })
    })
}

/// The byte ranges of the matches of `pattern` on `line`, left to right.
/// Matches don't overlap.
pub(crate) fn match_ranges<'a>(
    line: &'a str,
    pattern: &'a Pattern,
) -> impl Iterator<Item = Range<usize>> + Clone + 'a {
    line.match_indices(pattern.text.as_str())
        .map(|(byte, text)| byte..byte + text.len())
        .filter(move |range| !pattern.whole_word || is_whole_word_at(line, range.clone()))
}

/// The columns where matches of `pattern` start on `line`, in `direction`.
fn line_matches<'a>(
    line: &'a str,
    pattern: &'a Pattern,
    direction: Direction,
) -> impl Iterator<Item = usize> + Clone + 'a {
    let columns = match_ranges(line, pattern).map(|range| range.start).scan(
        (0, 0),
        move |(seen, column), byte| {
            *column += line.get(*seen..byte)?.chars().count();
            *seen = byte;
            Some(*column)
        },
    );
    match direction {
        Direction::Forward => Either::Left(columns),
        Direction::Backward => Either::Right(columns.collect::<Vec<_>>().into_iter().rev()),
    }
}

/// Whether the text at `range` of `line` has no keyword character just
/// before or after it.
fn is_whole_word_at(line: &str, range: Range<usize>) -> bool {
    let is_keyword = |c: Option<char>| c.is_some_and(|c| char_kind(c) == CharKind::Keyword);
    let before = line.get(..range.start).unwrap_or_default();
    let after = line.get(range.end..).unwrap_or_default();
    !(is_keyword(before.chars().next_back()) || is_keyword(after.chars().next()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str) -> Pattern {
        Pattern {
            text: text.to_owned(),
            whole_word: true,
        }
    }

    fn anywhere(text: &str) -> Pattern {
        Pattern {
            text: text.to_owned(),
            whole_word: false,
        }
    }

    #[yare::parameterized(
        on_a_word_start = { "foo bar", 0, Some((0, word("foo"))) },
        in_a_word = { "foo bar", 5, Some((4, word("bar"))) },
        on_a_word_end = { "foo bar", 6, Some((4, word("bar"))) },
        on_whitespace_before_a_word = { "foo  bar", 3, Some((5, word("bar"))) },
        on_punctuation_before_a_word = { "(foo)", 0, Some((1, word("foo"))) },
        punctuation_without_a_word_after = { "foo ->", 3, Some((4, anywhere("->"))) },
        in_punctuation_without_a_word_after = { "foo ->", 5, Some((4, anywhere("->"))) },
        trailing_whitespace = { "foo  ", 3, None },
        past_the_line_end = { "foo", 4, None },
        empty_line = { "", 0, None },
        multibyte_word = { "é café", 3, Some((2, word("café"))) },
    )]
    fn word_pattern_takes_the_word_at_or_after_the_column(
        line: &str,
        column: usize,
        expected: Option<(usize, Pattern)>,
    ) {
        assert_eq!(word_pattern(line, column), expected);
    }

    #[yare::parameterized(
        skips_a_match_inside_a_word = { (0, 0), word("foo"), Direction::Forward, 1, Some((1, 7)) },
        substring_matches_inside_a_word = { (0, 0), anywhere("foo"), Direction::Forward, 1, Some((1, 0)) },
        count_skips_matches = { (0, 0), word("foo"), Direction::Forward, 2, Some((2, 3)) },
        forward_wraps_to_the_start = { (2, 3), word("foo"), Direction::Forward, 1, Some((0, 0)) },
        a_match_at_from_comes_last = { (0, 0), word("foo"), Direction::Forward, 3, Some((0, 0)) },
        a_count_past_the_matches_wraps_again = { (0, 0), word("foo"), Direction::Forward, 4, Some((1, 7)) },
        a_count_many_laps_past_the_matches = { (0, 0), word("foo"), Direction::Forward, 8, Some((2, 3)) },
        backward_count_past_the_matches_wraps_again = { (0, 0), word("foo"), Direction::Backward, 5, Some((1, 7)) },
        from_inside_a_match_skips_it = { (1, 8), word("foo"), Direction::Forward, 1, Some((2, 3)) },
        previous_match = { (2, 3), word("foo"), Direction::Backward, 1, Some((1, 7)) },
        backward_wraps_to_the_end = { (0, 0), word("foo"), Direction::Backward, 1, Some((2, 3)) },
        backward_from_inside_a_match_finds_its_start = { (1, 8), word("foo"), Direction::Backward, 1, Some((1, 7)) },
        count_zero = { (0, 0), word("foo"), Direction::Forward, 0, None },
        no_match = { (0, 0), word("baz"), Direction::Forward, 1, None },
        punctuation_on_both_sides_is_a_word_boundary = { (0, 0), word("b"), Direction::Forward, 1, Some((2, 8)) },
        columns_count_characters = { (2, 0), word("foo"), Direction::Forward, 1, Some((2, 3)) },
        backward_columns_count_characters = { (2, 9), word("foo"), Direction::Backward, 1, Some((2, 3)) },
    )]
    fn find_moves_to_the_counted_match(
        from: (usize, usize),
        pattern: Pattern,
        direction: Direction,
        count: usize,
        expected: Option<(usize, usize)>,
    ) {
        let buffer = Buffer::new("foo bar\nfoobar foo\néé foo (b)\n");
        let (line, column) = from;
        let from = Position { line, column };
        let found = find(&buffer, from, &pattern, direction, count);
        assert_eq!(
            found,
            expected.map(|(line, column)| Position { line, column })
        );
    }

    #[yare::parameterized(
        forward_from_a_match_starts_after_its_end = { 0, Direction::Forward, 2 },
        forward_from_inside_a_match = { 1, Direction::Forward, 2 },
        forward_from_the_second_match = { 2, Direction::Forward, 4 },
        backward_from_a_match = { 4, Direction::Backward, 2 },
        backward_from_inside_a_match = { 5, Direction::Backward, 4 },
    )]
    fn find_skips_overlapping_matches(column: usize, direction: Direction, expected: usize) {
        let buffer = Buffer::new("aaaaaa\n");
        let found = find(
            &buffer,
            Position { line: 0, column },
            &anywhere("aa"),
            direction,
            1,
        );
        assert_eq!(
            found,
            Some(Position {
                line: 0,
                column: expected
            })
        );
    }

    #[yare::parameterized(
        whole_words_after_multibyte_text = { "é foo foobar foo", word("foo"), vec![3..6, 14..17] },
        anywhere_inside_words = { "é foo foobar foo", anywhere("foo"), vec![3..6, 7..10, 14..17] },
        matches_do_not_overlap = { "aaaaa", anywhere("aa"), vec![0..2, 2..4] },
        empty_line = { "", word("foo"), vec![] },
    )]
    fn match_ranges_are_byte_ranges_left_to_right(
        line: &str,
        pattern: Pattern,
        expected: Vec<Range<usize>>,
    ) {
        assert_eq!(match_ranges(line, &pattern).collect::<Vec<_>>(), expected);
    }

    #[test]
    fn find_in_an_empty_buffer_has_no_match() {
        let from = Position { line: 0, column: 0 };
        let found = find(&Buffer::new(""), from, &word("foo"), Direction::Forward, 1);
        assert_eq!(found, None);
    }
}
