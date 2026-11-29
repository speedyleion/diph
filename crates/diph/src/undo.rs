//! The edits made to one side, kept to undo and redo them.

use diph_core::Edit;

/// Lines of a side that one edit replaced.
pub(crate) struct Splice {
    /// Index of the first replaced line.
    pub(crate) start: usize,
    /// The lines from `start` before the edit.
    pub(crate) removed: Vec<String>,
    /// How many lines the edit put in place of `removed`.
    pub(crate) inserted: usize,
}

impl Splice {
    /// The splice that turns `after`, the lines `edit` made of `before`,
    /// back into `before`. `None` when `after` is `before`.
    pub(crate) fn reverting(before: &[String], after: &[String], edit: &Edit) -> Option<Self> {
        let start = edit.start.line;
        let removed = &before[start..(edit.deleted_end.line + 1).min(before.len())];
        let inserted = &after[start..(edit.inserted_end.line + 1).min(after.len())];
        (removed != inserted).then(|| Self {
            start,
            removed: removed.to_vec(),
            inserted: inserted.len(),
        })
    }
}

/// The edits of one command, in the order they were made.
#[derive(Default)]
pub(crate) struct Change {
    pub(crate) splices: Vec<Splice>,
}

/// One side's changes.
#[derive(Default)]
pub(crate) struct History {
    /// Changes to undo, the latest last.
    pub(crate) undo: Vec<Change>,
    /// Undone changes to redo, the latest undone last.
    pub(crate) redo: Vec<Change>,
    /// The change that edits are added to until [`Self::end_change`].
    open: Option<Change>,
}

impl History {
    /// Records the edit `splice` reverts as part of the open change, or as
    /// its own change when none is open, and forgets the undone changes.
    pub(crate) fn record(&mut self, splice: Splice) {
        self.redo.clear();
        match &mut self.open {
            Some(change) => change.splices.push(splice),
            None => self.undo.push(Change {
                splices: vec![splice],
            }),
        }
    }

    /// Ends the open change, if any, and opens a new one.
    pub(crate) fn start_change(&mut self) {
        self.end_change();
        self.open = Some(Change::default());
    }

    /// Ends the open change, so the next edit starts another.
    pub(crate) fn end_change(&mut self) {
        let change = self.open.take();
        self.undo
            .extend(change.filter(|change| !change.splices.is_empty()));
    }
}

#[cfg(test)]
mod tests {
    use diph_core::{Buffer, Edit, Position};

    use super::Splice;

    fn at(line: usize, column: usize) -> Position {
        Position { line, column }
    }

    #[yare::parameterized(
        typing_into_a_side_without_lines = { "", |b| b.insert(at(0, 0), "a") },
        a_new_line_at_the_end = { "a\nb", |b| b.insert(at(1, 1), "\nc\n") },
        lines_joined_across = { "one\ntwo\nthree\n", |b| b.delete(at(0, 2)..at(2, 1)) },
        the_rest_of_the_buffer = { "one\ntwo\n", |b| b.delete(at(0, 1)..at(9, 0)) },
        every_line_replaced_with_none = { "a\nb\n", |b| b.replace_lines(0..2, &[]) },
        lines_added_past_the_last = { "a\r\nb\r\n", |b| b.replace_lines(2..2, &["c".to_owned()]) },
    )]
    fn reverting_splice_restores_the_text(text: &str, edit: fn(&mut Buffer) -> Edit) {
        let mut buffer = Buffer::new(text);
        let before = buffer.lines().to_vec();
        let edited = edit(&mut buffer);
        let splice = Splice::reverting(&before, buffer.lines(), &edited).unwrap();

        let lines = splice.start..splice.start + splice.inserted;
        buffer.replace_lines(lines, &splice.removed);

        assert_eq!(buffer.text(), text);
    }

    #[test]
    fn an_edit_that_changes_nothing_has_no_reverting_splice() {
        let mut buffer = Buffer::new("one\n");
        let before = buffer.lines().to_vec();
        let edited = buffer.delete(at(0, 2)..at(0, 1));
        assert!(Splice::reverting(&before, buffer.lines(), &edited).is_none());
    }
}
