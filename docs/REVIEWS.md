# Review Comments

Pressing `r` in normal mode opens a review comment box under the cursor
position. While in the review comment box the keyboard behaves like in insert
mode.

One can also select multiple lines to create a review comment relating to the
entire selection.

`r` on a line that already has a review comment opens that review comment to
edit.

## Review Comment Mode Keybindings

| Key | action |
| --- | --- |
| `Enter` | save the review comment and return to normal mode |
| `Escape` | discard modifications and return to normal mode |

Saving an empty review comment deletes it.
Review comments are written to the file named by the `--review` command line
argument.

## Navigating Review Comments

| Key | Opens or moves to a review comment |
| --- | --- |
| `r` | a review comment box on the selection, or the cursor's line |
| `]r` | to the next comment |
| `[r` | to the previous comment |
