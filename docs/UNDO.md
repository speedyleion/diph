# Undo

| Key | In normal mode |
| --- | --- |
| `u` | undoes the last change to the cursor's side |
| `Ctrl+r` | redoes the last undone change to the cursor's side |

A count before either key repeats it. A change is everything one command
did: an insert session from entering insert mode to `Escape`, one delete,
or one `do` or `dp`. Moving the cursor with an arrow key in insert mode
starts a new change.

Each side keeps its own changes. `dp` changes the other side, so undoing it
takes moving to that side first. After an undo or redo the cursor is on the
first line it put back.

Saving keeps the changes to undo, and reloading forgets them. Undo leaves
review comments as they are.
