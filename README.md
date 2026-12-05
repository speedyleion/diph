# diph

A side-by-side diff tool that supports local review comments.

## Use with git

```sh
git config --global difftool.diph.cmd \
  'diph "$LOCAL" "$REMOTE" --label "$MERGED" --label "$MERGED" --review "$(git rev-parse --show-toplevel)/.diph-review.json"'
```

The `--label` argument specifies the filename to display on each side's title
bar, the first for the left side and the second for the right. This can be used
to show a file's path in the repository instead of git's temporary file.

## Keyboard commands

The full list of keys, grouped by mode, is in
[docs/MOTIONS.md](docs/MOTIONS.md),
[docs/CHANGES.md](docs/CHANGES.md),
[docs/SELECTIONS.md](docs/SELECTIONS.md),
[docs/REVIEWS.md](docs/REVIEWS.md),
[docs/MARKS.md](docs/MARKS.md),
[docs/SEARCH.md](docs/SEARCH.md),
[docs/INSERT.md](docs/INSERT.md),
and [docs/FILES.md](docs/FILES.md).

## Review comments

Pressing `r` in normal mode will start a review comment at the cursor position.
Enter or the Comment button saves the comment, and Shift+Enter starts a new line
in it. Escape or the Cancel button discards it. Pressing `r` on a commented line
edits the comment. Saving an empty comment deletes it.
`--review <file>` specifies a file to save review comments to. Comments from
multiple files can be written to the same review file. Re-opening a file in
`diph` and adding or removing comments will replace all comments in the review
file for the file(s) being diffed.

`]r` and `[r` move to the next and previous review comment
