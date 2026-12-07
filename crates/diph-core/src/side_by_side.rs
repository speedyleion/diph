//! Aligns two texts line by line for a side-by-side view.

use std::ops::Range;

use similar::utils::TextDiffRemapper;
use similar::{ChangeTag, DiffTag, TextDiff};

use crate::Buffer;

/// The algorithm used to align lines when diffing two buffers.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    strum::EnumIter,
    strum::EnumString,
    strum::IntoStaticStr,
)]
#[strum(serialize_all = "title_case")]
pub enum DiffAlgorithm {
    #[default]
    Myers,
    Patience,
    Histogram,
    RawMyers,
    Hunt,
    #[strum(serialize = "LCS")]
    Lcs,
}

impl DiffAlgorithm {
    /// The names of the supported algorithms, in the order to list them.
    pub fn names() -> impl Iterator<Item = &'static str> {
        <Self as strum::IntoEnumIterator>::iter().map(Into::into)
    }
}

impl From<DiffAlgorithm> for similar::Algorithm {
    fn from(algorithm: DiffAlgorithm) -> Self {
        match algorithm {
            DiffAlgorithm::Myers => similar::Algorithm::Myers,
            DiffAlgorithm::Patience => similar::Algorithm::Patience,
            DiffAlgorithm::Histogram => similar::Algorithm::Histogram,
            DiffAlgorithm::RawMyers => similar::Algorithm::RawMyers,
            DiffAlgorithm::Hunt => similar::Algorithm::Hunt,
            DiffAlgorithm::Lcs => similar::Algorithm::Lcs,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Equal,
    /// The line exists only on the left side.
    LeftOnly,
    /// The line exists only on the right side.
    RightOnly,
    /// A left and a right line that differ, paired up inside a changed block.
    Changed,
}

/// One row of the side-by-side view: the left and right lines shown opposite
/// each other. A side is `None` where the other side has a line with nothing
/// opposite it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub left: Option<Line>,
    pub right: Option<Line>,
}

/// One side's line in a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// Index of the line in its side's buffer.
    pub index: usize,
    /// For [`RowKind::Changed`] rows, byte ranges of the words that are not in
    /// the line opposite. Empty for other kinds.
    pub changed_words: Vec<Range<usize>>,
}

/// The rows of a side-by-side view of two buffers.
pub struct SideBySide {
    /// The left and right buffer, whose lines the rows name by index.
    buffers: [Buffer; 2],
    algorithm: DiffAlgorithm,
    rows: Vec<Row>,
    /// Indices into `rows` where each run of differing rows starts.
    changes: Vec<usize>,
    /// For the left and right side, the index into `rows` of each line.
    line_rows: [Vec<usize>; 2],
}

impl SideBySide {
    /// The diff of the left and right `buffers` using [`DiffAlgorithm::default`].
    pub fn new(buffers: [Buffer; 2]) -> Self {
        Self::build(buffers, &[], DiffAlgorithm::default())
    }

    /// The diff of the left and right `buffers` using `algorithm`.
    pub fn with_algorithm(buffers: [Buffer; 2], algorithm: DiffAlgorithm) -> Self {
        Self::build(buffers, &[], algorithm)
    }

    /// The diff of the left and right `buffers`, with each pair in `anchors`
    /// forcing a left line to align opposite a right line. Each pair is a
    /// `(left_line, right_line)` index, and they must be sorted by left line
    /// with no duplicate left or right lines. The anchor lines are always
    /// aligned opposite each other; the lines before them are diffed
    /// independently from the lines after them.
    pub fn with_anchors(buffers: [Buffer; 2], anchors: &[(usize, usize)]) -> Self {
        Self::build(buffers, anchors, DiffAlgorithm::default())
    }

    fn build(buffers: [Buffer; 2], anchors: &[(usize, usize)], algorithm: DiffAlgorithm) -> Self {
        let [left, right] = &buffers;
        let left_lines: Vec<_> = left.lines().iter().map(String::as_str).collect();
        let right_lines: Vec<_> = right.lines().iter().map(String::as_str).collect();

        let mut rows = Vec::new();
        let mut changes = Vec::new();

        // Split the line ranges into segments at each anchor. Each segment is
        // diffed independently; the anchor line closes the segment before it.
        for (left_seg, right_seg) in segments(left_lines.len(), right_lines.len(), anchors) {
            diff_segment(
                &left_lines[left_seg.clone()],
                &right_lines[right_seg.clone()],
                left_seg.start,
                right_seg.start,
                algorithm,
                &mut rows,
                &mut changes,
            );
        }

        let line_rows = [0, 1].map(|side| side_line_rows(&rows, side));
        Self {
            buffers,
            algorithm,
            rows,
            changes,
            line_rows,
        }
    }

    pub fn algorithm(&self) -> DiffAlgorithm {
        self.algorithm
    }

    pub fn buffers(&self) -> &[Buffer; 2] {
        &self.buffers
    }

    /// Consumes `self` and returns its buffers.
    pub fn into_buffers(self) -> [Buffer; 2] {
        self.buffers
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Indices into [`Self::rows`] where each run of differing rows starts.
    pub fn changes(&self) -> &[usize] {
        &self.changes
    }

    /// Edits the buffer of `side`, 0 for the left and 1 for the right, with
    /// `edit`, then aligns the rows to the edited text. Returns what `edit`
    /// returns.
    pub fn edit<R>(
        &mut self,
        side: usize,
        anchors: &[(usize, usize)],
        edit: impl FnOnce(&mut Buffer) -> R,
    ) -> R {
        let edited = edit(&mut self.buffers[side]);
        *self = Self::build(std::mem::take(&mut self.buffers), anchors, self.algorithm);
        edited
    }

    /// Rebuilds the diff rows from the current buffers using `anchors`,
    /// without changing either buffer's text.
    pub fn realign(&mut self, anchors: &[(usize, usize)]) {
        *self = Self::build(std::mem::take(&mut self.buffers), anchors, self.algorithm);
    }

    /// Rebuilds the diff rows from the current buffers using `algorithm` and
    /// `anchors`, without changing either buffer's text.
    pub fn set_algorithm(&mut self, algorithm: DiffAlgorithm, anchors: &[(usize, usize)]) {
        if self.algorithm == algorithm {
            return;
        }
        *self = Self::build(std::mem::take(&mut self.buffers), anchors, algorithm);
    }

    /// The index into `rows` of the `line`th line of `side`, 0 for the left
    /// side and 1 for the right.
    pub fn row_of(&self, side: usize, line: usize) -> usize {
        self.line_rows[side][line]
    }

    /// The left and right lines of the change that `line` of `side` is in,
    /// or else of the change that starts in the row below it. On the side's
    /// first line, when neither exists, the change above it instead. `None`
    /// when no change qualifies.
    pub fn change_at(&self, side: usize, line: usize) -> Option<[Range<usize>; 2]> {
        let row = self.row_of(side, line);
        let above = self.changes.partition_point(|&start| start <= row);
        let index = match above.checked_sub(1) {
            Some(index) if self.change_rows(index).contains(&row) => index,
            _ if self.changes.get(above) == Some(&(row + 1)) => above,
            Some(index) if line == 0 => index,
            _ => return None,
        };
        let rows = self.change_rows(index);
        Some([0, 1].map(|side| {
            let lines = &self.line_rows[side];
            lines.partition_point(|&r| r < rows.start)..lines.partition_point(|&r| r < rows.end)
        }))
    }

    /// The rows of the change at `index` of [`Self::changes`].
    pub fn change_rows(&self, index: usize) -> Range<usize> {
        let start = self.changes[index];
        let next = self.changes.get(index + 1).copied();
        let rows = &self.rows[start..next.unwrap_or(self.rows.len())];
        let len = rows.iter().take_while(|r| r.kind != RowKind::Equal).count();
        start..start + len
    }

    /// The line of `side` in `row` or above it. When all of the side's lines
    /// are below `row`, its first line instead. `None` when `side` has no
    /// lines.
    pub fn line_at(&self, side: usize, row: usize) -> Option<usize> {
        let rows = &self.line_rows[side];
        rows.first()?;
        Some(rows.partition_point(|&r| r <= row).saturating_sub(1))
    }
}

/// The left and right line ranges of each segment to diff independently.
/// Anchors split the ranges: segment N covers up to and including the Nth
/// anchor line, and the last segment covers the rest.
fn segments(
    left_len: usize,
    right_len: usize,
    anchors: &[(usize, usize)],
) -> impl Iterator<Item = (Range<usize>, Range<usize>)> + '_ {
    let starts = std::iter::once((0, 0)).chain(anchors.iter().map(|&(l, r)| (l, r)));
    let ends = anchors
        .iter()
        .map(move |&(l, r)| (l.min(left_len), r.min(right_len)))
        .chain(std::iter::once((left_len, right_len)));
    starts
        .zip(ends)
        .map(|((ls, rs), (le, re))| (ls..le, rs..re))
}

/// Diffs `left_seg` against `right_seg`, appending to `rows` and `changes`.
/// `left_offset` and `right_offset` are the starting line indices of the
/// segments in their respective buffers, used to set each `Line`'s `index`.
fn diff_segment(
    left_seg: &[&str],
    right_seg: &[&str],
    left_offset: usize,
    right_offset: usize,
    algorithm: DiffAlgorithm,
    rows: &mut Vec<Row>,
    changes: &mut Vec<usize>,
) {
    let diff = TextDiff::configure()
        .algorithm(algorithm.into())
        .diff_slices(left_seg, right_seg);
    for op in diff.ops() {
        let (tag, left, right) = op.as_tag_tuple();
        // similar merges neighboring deletes and inserts into one op, so
        // each differing op is a change of its own.
        if tag != DiffTag::Equal {
            changes.push(rows.len());
        }
        // Pair lines from the top of each block. In a changed block the
        // longer side's leftovers have nothing opposite them.
        for i in 0..left.len().max(right.len()) {
            let left = (i < left.len()).then_some(left.start + i);
            let right = (i < right.len()).then_some(right.start + i);
            let (kind, (left_words, right_words)) = match (tag, left, right) {
                (DiffTag::Equal, ..) => (RowKind::Equal, Default::default()),
                (_, Some(l), Some(r)) => {
                    (RowKind::Changed, word_changes(left_seg[l], right_seg[r]))
                }
                (_, Some(_), None) => (RowKind::LeftOnly, Default::default()),
                _ => (RowKind::RightOnly, Default::default()),
            };
            rows.push(Row {
                kind,
                left: left.map(|index| Line {
                    index: index + left_offset,
                    changed_words: left_words,
                }),
                right: right.map(|index| Line {
                    index: index + right_offset,
                    changed_words: right_words,
                }),
            });
        }
    }
}

/// The index into `rows` of each of `side`'s lines, in order.
fn side_line_rows(rows: &[Row], side: usize) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, r)| [&r.left, &r.right][side].is_some())
        .map(|(row, _)| row)
        .collect()
}

/// Byte ranges of the words in `left` that are not in `right`, and of the
/// words in `right` that are not in `left`.
fn word_changes(left: &str, right: &str) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    let diff = TextDiff::configure().diff_unicode_words(left, right);
    let remapper = TextDiffRemapper::from_text_diff(&diff, left, right);
    let slices: Vec<_> = diff
        .ops()
        .iter()
        .flat_map(|op| remapper.iter_slices(op))
        .collect();
    (
        ranges_in(left, &slices, ChangeTag::Delete),
        ranges_in(right, &slices, ChangeTag::Insert),
    )
}

/// Byte ranges in `line` of the slices tagged `tag`, which must borrow from
/// `line`.
fn ranges_in(line: &str, slices: &[(ChangeTag, &str)], tag: ChangeTag) -> Vec<Range<usize>> {
    slices
        .iter()
        .filter(|(t, _)| *t == tag)
        .filter_map(|(_, slice)| line.substr_range(slice).map(Into::into))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BytePosition, Position};
    use insta::assert_snapshot;

    /// Draws the rows of the diff of `left` and `right` as text: a kind
    /// marker, then each side's 1-based line number and text, with changed
    /// words in brackets.
    fn render(left: &str, right: &str) -> String {
        let diff = SideBySide::new([Buffer::new(left), Buffer::new(right)]);
        render_diff(&diff)
    }

    /// Draws the rows of an already-built `diff` as text, in the same format
    /// as `render`.
    fn render_diff(diff: &SideBySide) -> String {
        let [left, right] = diff.buffers();
        let mut out = String::new();
        for row in diff.rows() {
            let marker = match row.kind {
                RowKind::Equal => ' ',
                RowKind::LeftOnly => '<',
                RowKind::RightOnly => '>',
                RowKind::Changed => '~',
            };
            let left_side = render_side(left, row.left.as_ref());
            let right_side = render_side(right, row.right.as_ref());
            out += format!("{marker} {left_side:<26}| {right_side}").trim_end();
            out += "\n";
        }
        out += &format!("changes at {:?}", diff.changes());
        out
    }

    /// One side of a rendered row: the 1-based line number and the text
    /// from `buffer`, with the changed words in brackets. Empty if the side
    /// has no line.
    fn render_side(buffer: &Buffer, line: Option<&Line>) -> String {
        let Some(line) = line else {
            return String::new();
        };
        let mut text = buffer.lines()[line.index].clone();
        for r in line.changed_words.iter().rev() {
            text.insert(r.end, ']');
            text.insert(r.start, '[');
        }
        format!("{} {text}", line.index + 1)
    }

    #[test]
    fn pairs_replaced_lines_and_leaves_the_rest_unpaired() {
        let left = "keep\nlet x = 1;\nlet y = 2;\ngone\ntail\n";
        let right = "fresh\nkeep\nlet x = 10;\ntail\nextra\n";
        assert_snapshot!(render(left, right), @r"
        >                           | 1 fresh
          1 keep                    | 2 keep
        ~ 2 let x = [1];            | 3 let x = [10];
        < 3 let y = 2;              |
        < 4 gone                    |
          5 tail                    | 4 tail
        >                           | 5 extra
        changes at [0, 2, 6]
        ");
    }

    #[test]
    fn marks_changed_words_in_replaced_lines() {
        let left = "let total = a + b;\nfoo(one, two)\nsame\n";
        let right = "let sum = a + b + c;\nfoo(two)\nsame\n";
        assert_snapshot!(render(left, right), @r"
        ~ 1 let [total] = a + b;    | 1 let [sum] = a + b[ + c];
        ~ 2 foo([one, ]two)         | 2 foo(two)
          3 same                    | 3 same
        changes at [0]
        ");
    }

    #[test]
    fn keeps_dotted_names_as_one_word() {
        let left = "counts.entry(word.to_string())\n";
        let right = "counts.entry(word.to_lowercase())\n";
        assert_snapshot!(render(left, right), @r"
        ~ 1 counts.entry([word.to_string]())| 1 counts.entry([word.to_lowercase]())
        changes at [0]
        ");
    }

    #[test]
    fn marks_multibyte_words_on_char_boundaries() {
        assert_snapshot!(render("café ok\n", "naïve ok\n"), @r"
        ~ 1 [café] ok               | 1 [naïve] ok
        changes at [0]
        ");
    }

    #[test]
    fn ignores_line_ending_differences() {
        let diff = SideBySide::new([Buffer::new("a\r\nb\r\nc"), Buffer::new("a\nb\nc\n")]);
        assert!(diff.rows().iter().all(|r| r.kind == RowKind::Equal));
    }

    #[test]
    fn empty_left_side_is_all_right_only() {
        assert_snapshot!(render("", "a\nb"), @r"
        >                           | 1 a
        >                           | 2 b
        changes at [0]
        ");
    }

    /// The diff of four lines on the left against the first and last of
    /// them on the right, which has no line in rows 1 and 2.
    fn two_lines_deleted() -> SideBySide {
        SideBySide::new([Buffer::new("a\nb\nc\nd\n"), Buffer::new("a\nd\n")])
    }

    #[yare::parameterized(
        a_left_line_sits_in_its_own_row = { 0, 2, 2 },
        a_right_line_after_a_deletion_sits_below_it = { 1, 1, 3 },
    )]
    fn row_of(side: usize, line: usize, row: usize) {
        assert_eq!(two_lines_deleted().row_of(side, line), row);
    }

    #[yare::parameterized(
        a_row_with_a_line_has_that_line = { 0, 2, Some(2) },
        a_row_without_one_has_the_line_above = { 1, 1, Some(0) },
        a_row_past_the_last_line_has_the_last_line = { 0, 9, Some(3) },
    )]
    fn line_at(side: usize, row: usize, line: Option<usize>) {
        assert_eq!(two_lines_deleted().line_at(side, row), line);
    }

    #[test]
    fn a_row_before_the_first_line_has_the_first_line() {
        let diff = SideBySide::new([Buffer::new("a\nb\n"), Buffer::new("b\n")]);
        assert_eq!(diff.line_at(1, 0), Some(0));
    }

    #[test]
    fn a_side_without_lines_has_no_line_at_any_row() {
        let diff = SideBySide::new([Buffer::new(""), Buffer::new("a\n")]);
        assert_eq!(diff.line_at(0, 0), None);
    }

    /// The diff of "a b c d e f" against a right side with "b" changed and
    /// "e" deleted, so a two-sided change and a one-sided change.
    fn two_changes() -> SideBySide {
        SideBySide::new([
            Buffer::new("a\nb\nc\nd\ne\nf\n"),
            Buffer::new("a\nB\nc\nd\nf\n"),
        ])
    }

    #[yare::parameterized(
        a_line_in_a_change_has_that_change = { 1, 1, Some([1..2, 1..2]) },
        a_line_just_above_a_change_has_it = { 1, 0, Some([1..2, 1..2]) },
        a_line_just_below_a_change_has_none = { 1, 2, None },
        a_line_before_deleted_lines_has_them = { 1, 3, Some([4..5, 4..4]) },
        a_line_after_deleted_lines_has_none = { 1, 4, None },
        the_other_side_finds_the_same_change = { 0, 4, Some([4..5, 4..4]) },
    )]
    fn change_at(side: usize, line: usize, lines: Option<[Range<usize>; 2]>) {
        assert_eq!(two_changes().change_at(side, line), lines);
    }

    #[test]
    fn the_first_line_has_the_change_above_it() {
        let diff = SideBySide::new([Buffer::new("x\ny\na\nb\n"), Buffer::new("a\nb\n")]);
        assert_eq!(diff.change_at(1, 0), Some([0..2, 0..0]));
    }

    #[test]
    fn a_change_ends_where_an_anchored_change_starts() {
        let diff =
            SideBySide::with_anchors([Buffer::new("a\nb\n"), Buffer::new("c\nd\n")], &[(1, 1)]);
        assert_eq!(diff.change_at(1, 0), Some([0..1, 0..1]));
    }

    #[yare::parameterized(
        one_row = { "a\nb\nc\n", "a\nB\nc\n", &[], 0, 1..2 },
        multi_row = { "a\nb\nc\nd\n", "a\nB\nC\nd\n", &[], 0, 1..3 },
        one_sided = { "a\nb\nc\nd\n", "a\nd\n", &[], 0, 1..3 },
        anchored_first = { "a\nb\nc\nd\n", "a\nB\nC\nd\n", &[(2, 2)], 0, 1..2 },
        anchored_second = { "a\nb\nc\nd\n", "a\nB\nC\nd\n", &[(2, 2)], 1, 2..3 },
    )]
    fn change_rows(
        left: &str,
        right: &str,
        anchors: &[(usize, usize)],
        index: usize,
        expected: Range<usize>,
    ) {
        let diff = SideBySide::with_anchors([Buffer::new(left), Buffer::new(right)], anchors);
        assert_eq!(diff.change_rows(index), expected);
    }

    #[test]
    fn one_anchor_aligns_the_two_segments_independently() {
        let left = "foo\n}\nbar\n}\n";
        let right = "bar\n}\nfoo\n}\n";
        assert_snapshot!(render_diff(&SideBySide::with_anchors(
            [Buffer::new(left), Buffer::new(right)],
            &[(1, 3)],
        )), @r"
        >                           | 1 bar
        >                           | 2 }
          1 foo                     | 3 foo
          2 }                       | 4 }
        < 3 bar                     |
        < 4 }                       |
        changes at [0, 4]
        ");
        assert_snapshot!(render(left, right), @r"
        >                           | 1 bar
        >                           | 2 }
          1 foo                     | 3 foo
        < 2 }                       |
        < 3 bar                     |
          4 }                       | 4 }
        changes at [0, 3]
        ");
    }

    #[test]
    fn multiple_anchors_produce_independent_segments() {
        let left = "a\nb\nc\n";
        let right = "b\na\nc\nb\n";
        assert_snapshot!(render_diff(&SideBySide::with_anchors(
            [Buffer::new(left), Buffer::new(right)],
            &[(0, 1), (1, 3)],
        )), @r"
        >                           | 1 b
          1 a                       | 2 a
        >                           | 3 c
          2 b                       | 4 b
        < 3 c                       |
        changes at [0, 2, 4]
        ");
        assert_snapshot!(render(left, right), @r"
        >                           | 1 b
          1 a                       | 2 a
        < 2 b                       |
          3 c                       | 3 c
        >                           | 4 b
        changes at [0, 2, 4]
        ");
    }

    #[test]
    fn anchor_on_the_first_line_constrains_the_first_segment() {
        // Anchor (0, 1) with left "x\ny" and right "a\nx\ny": without an
        // anchor "x" aligns opposite "x" with "a" right-only before it.
        // With the anchor, segment 1 is "x" vs "a\nx" (a is right-only,
        // x is equal) and segment 2 is "y" vs "y" (equal).
        let left = "x\ny\n";
        let right = "a\nx\ny\n";
        let diff = SideBySide::with_anchors([Buffer::new(left), Buffer::new(right)], &[(0, 1)]);
        assert_snapshot!(render_diff(&diff), @r"
        >                           | 1 a
          1 x                       | 2 x
          2 y                       | 3 y
        changes at [0]
        ");
        assert_eq!(diff.rows().len(), 3);
        assert_snapshot!(render(left, right), @r"
        >                           | 1 a
          1 x                       | 2 x
          2 y                       | 3 y
        changes at [0]
        ");
    }

    #[test]
    fn anchor_on_the_last_line_constrains_the_final_segment() {
        // Anchor (1, 2) with left "a\nz" and right "b\nc\nz": without an
        // anchor the diff sees "a" vs "b\nc" as changes and "z" equal.
        // With the anchor, segment 1 is "a\nz" vs "b\nc\nz" (a↔b changed,
        // c right-only, z equal) and segment 2 is empty.
        let left = "a\nz\n";
        let right = "b\nc\nz\n";
        let diff = SideBySide::with_anchors([Buffer::new(left), Buffer::new(right)], &[(1, 2)]);
        assert_snapshot!(render_diff(&diff), @r"
        ~ 1 [a]                     | 1 [b]
        >                           | 2 c
          2 z                       | 3 z
        changes at [0]
        ");
        assert_eq!(diff.rows().len(), 3);
        assert_snapshot!(render(left, right), @r"
        ~ 1 [a]                     | 1 [b]
        >                           | 2 c
          2 z                       | 3 z
        changes at [0]
        ");
    }

    #[test]
    fn no_anchors_matches_new() {
        let left = "keep\nlet x = 1;\nlet y = 2;\ngone\ntail\n";
        let right = "fresh\nkeep\nlet x = 10;\ntail\nextra\n";
        let anchored = SideBySide::with_anchors([Buffer::new(left), Buffer::new(right)], &[]);
        let plain = SideBySide::new([Buffer::new(left), Buffer::new(right)]);
        assert_eq!(anchored.rows(), plain.rows());
        assert_eq!(anchored.changes(), plain.changes());
    }

    /// The diff of four lines on the left against the first and last of
    /// them on the right, after inserting the middle two on the right.
    fn deleted_lines_put_back() -> SideBySide {
        let mut diff = two_lines_deleted();
        let at = Position { line: 1, column: 0 };
        diff.edit(1, &[], |buffer| buffer.insert(at, "b\nc\n"));
        diff
    }

    #[test]
    fn edit_aligns_the_rows_to_the_edited_text() {
        let diff = deleted_lines_put_back();
        assert!(diff.rows().iter().all(|r| r.kind == RowKind::Equal));
    }

    #[test]
    fn edit_finds_the_edited_lines_rows() {
        assert_eq!(deleted_lines_put_back().row_of(1, 3), 3);
    }

    #[test]
    fn edit_returns_what_the_edit_returns() {
        let mut diff = two_lines_deleted();
        let at = Position { line: 0, column: 1 };
        let edit = diff.edit(0, &[], |buffer| buffer.insert(at, "!"));
        assert_eq!(edit.inserted_end, BytePosition { line: 0, byte: 2 });
    }

    #[yare::parameterized(
        myers = { "Myers", Some(DiffAlgorithm::Myers) },
        patience = { "Patience", Some(DiffAlgorithm::Patience) },
        histogram = { "Histogram", Some(DiffAlgorithm::Histogram) },
        raw_myers = { "Raw Myers", Some(DiffAlgorithm::RawMyers) },
        hunt = { "Hunt", Some(DiffAlgorithm::Hunt) },
        lcs = { "LCS", Some(DiffAlgorithm::Lcs) },
        unknown = { "no such algorithm", None },
    )]
    fn diff_algorithm_named(name: &str, expected: Option<DiffAlgorithm>) {
        assert_eq!(name.parse::<DiffAlgorithm>().ok(), expected);
    }

    #[test]
    fn diff_algorithm_names_round_trip() {
        for name in DiffAlgorithm::names() {
            assert_eq!(
                name.parse::<DiffAlgorithm>().ok().map(|n| n.into()),
                Some(name)
            );
        }
    }

    #[test]
    fn set_algorithm_rebuilds_rows_and_preserves_anchors() {
        let left = "start1\na\n}\n}\n}\nend1\n";
        let right = "start2\n}\n}\n}\na\nend2\n";
        let mut diff = SideBySide::new([Buffer::new(left), Buffer::new(right)]);
        let myers_rows = diff.rows().to_vec();

        diff.set_algorithm(DiffAlgorithm::Patience, &[]);

        assert_eq!(diff.algorithm(), DiffAlgorithm::Patience);
        assert_ne!(diff.rows(), myers_rows);

        diff.set_algorithm(DiffAlgorithm::Patience, &[(0, 0)]);
        assert_eq!(diff.rows()[0].kind, RowKind::Changed);
    }

    #[test]
    fn edit_and_realign_preserve_algorithm() {
        let mut diff = SideBySide::with_algorithm(
            [Buffer::new("a\nb\n"), Buffer::new("a\nc\n")],
            DiffAlgorithm::Histogram,
        );
        diff.edit(1, &[], |b| b.insert(Position { line: 1, column: 1 }, "!"));
        assert_eq!(diff.algorithm(), DiffAlgorithm::Histogram);
        diff.realign(&[]);
        assert_eq!(diff.algorithm(), DiffAlgorithm::Histogram);
    }
}
