//! Finding text in a buffer.

use diph_core::{Buffer, Position};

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

/// A pattern for the word under or after `column` on `line`, with the
/// column the word starts at: the keyword there, matched as a whole word,
/// or else the run of punctuation there, matched anywhere. None when the
/// line has neither from `column` on.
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
/// in `direction`, wrapping around at the buffer's ends. A match starting
/// at `from` comes last, after wrapping. None when `pattern` has no match
/// or `count` is 0.
pub(crate) fn find(
    buffer: &Buffer,
    from: Position,
    pattern: &Pattern,
    direction: Direction,
    count: usize,
) -> Option<Position> {
    let matches: Vec<Position> = buffer
        .lines()
        .iter()
        .enumerate()
        .flat_map(|(line, text)| {
            line_matches(text, pattern).map(move |column| Position { line, column })
        })
        .collect();
    let steps = count.checked_sub(1)? % matches.len().max(1);
    match direction {
        Direction::Forward => {
            let (before, after) = matches.split_at(matches.partition_point(|&m| m <= from));
            after.iter().chain(before).nth(steps).copied()
        }
        Direction::Backward => {
            let (before, after) = matches.split_at(matches.partition_point(|&m| m < from));
            before
                .iter()
                .rev()
                .chain(after.iter().rev())
                .nth(steps)
                .copied()
        }
    }
}

/// The columns where matches of `pattern` start on `line`, including
/// matches that overlap.
fn line_matches<'a>(line: &'a str, pattern: &'a Pattern) -> impl Iterator<Item = usize> + 'a {
    line.char_indices()
        .enumerate()
        .filter(|&(_, (byte, _))| is_match_at(line, byte, pattern))
        .map(|(column, _)| column)
}

/// Whether a match of `pattern` starts at byte `byte` of `line`.
fn is_match_at(line: &str, byte: usize, pattern: &Pattern) -> bool {
    let (before, rest) = line.split_at(byte);
    let Some(after) = rest.strip_prefix(&pattern.text) else {
        return false;
    };
    let is_keyword = |c: Option<char>| c.is_some_and(|c| char_kind(c) == CharKind::Keyword);
    !pattern.whole_word
        || !(is_keyword(before.chars().next_back()) || is_keyword(after.chars().next()))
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

    fn at(line: usize, column: usize) -> Position {
        Position { line, column }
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
        skips_a_match_inside_a_word = { at(0, 0), word("foo"), Direction::Forward, 1, Some(at(1, 7)) },
        substring_matches_inside_a_word = { at(0, 0), anywhere("foo"), Direction::Forward, 1, Some(at(1, 0)) },
        count_skips_matches = { at(0, 0), word("foo"), Direction::Forward, 2, Some(at(2, 2)) },
        forward_wraps_to_the_start = { at(2, 2), word("foo"), Direction::Forward, 1, Some(at(0, 0)) },
        a_match_at_from_comes_last = { at(0, 0), word("foo"), Direction::Forward, 3, Some(at(0, 0)) },
        a_count_past_the_matches_wraps_again = { at(0, 0), word("foo"), Direction::Forward, 4, Some(at(1, 7)) },
        from_inside_a_match_skips_it = { at(1, 8), word("foo"), Direction::Forward, 1, Some(at(2, 2)) },
        previous_match = { at(2, 2), word("foo"), Direction::Backward, 1, Some(at(1, 7)) },
        backward_wraps_to_the_end = { at(0, 0), word("foo"), Direction::Backward, 1, Some(at(2, 2)) },
        backward_from_inside_a_match_finds_it = { at(1, 8), word("foo"), Direction::Backward, 1, Some(at(1, 7)) },
        count_zero = { at(0, 0), word("foo"), Direction::Forward, 0, None },
        no_match = { at(0, 0), word("baz"), Direction::Forward, 1, None },
        punctuation_on_both_sides_is_a_word_boundary = { at(0, 0), word("b"), Direction::Forward, 1, Some(at(2, 7)) },
        columns_count_characters = { at(2, 0), word("foo"), Direction::Forward, 1, Some(at(2, 2)) },
    )]
    fn find_moves_to_the_counted_match(
        from: Position,
        pattern: Pattern,
        direction: Direction,
        count: usize,
        expected: Option<Position>,
    ) {
        let buffer = Buffer::new("foo bar\nfoobar foo\né foo (b)\n");
        assert_eq!(find(&buffer, from, &pattern, direction, count), expected);
    }

    #[test]
    fn find_takes_overlapping_matches() {
        let buffer = Buffer::new("aaa\n");
        let found = find(&buffer, at(0, 0), &anywhere("aa"), Direction::Forward, 1);
        assert_eq!(found, Some(at(0, 1)));
    }

    #[test]
    fn find_in_an_empty_buffer_has_no_match() {
        let found = find(
            &Buffer::new(""),
            at(0, 0),
            &word("foo"),
            Direction::Forward,
            1,
        );
        assert_eq!(found, None);
    }
}
