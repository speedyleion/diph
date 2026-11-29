# Undo

| Key | In normal mode |
| --- | --- |
| `u`, `Ctrl+z` | undoes the last change to the cursor's side |
| `Ctrl+r`, `Ctrl+Shift+z` | redoes the last undo on the cursor's side |

On macOS `Ctrl+z` and `Ctrl+Shift+z` are `Cmd+z` and `Cmd+Shift+z`. Undo
and Redo are also on the **Edit** menu, with the same shortcuts. They act
only in normal mode.

A count before either key repeats it. A change is everything one command
did: an insert session from entering insert mode to `Escape`, one delete,
or one `do` or `dp`. Moving the cursor with an arrow key in insert mode
starts a new change.

Each side keeps its own changes. `dp` changes the other side, so undoing it
takes moving to that side first. After an undo or redo the cursor is on the
first line it put back.

Saving keeps the changes to undo, and reloading forgets them. Undo leaves
review comments as they are.
