# Editing

## Delete

| Key | Deletes |
| --- | --- |
| `d{motion}` | text targeted by the motion |
| `dd` | the current line |
| `dw` | to the end of the current word |
| `diw` | the current word |
| `daw` | the current word and surrounding whitespace |

Delete is an operator that acts on a motion. Type `d` followed by a motion to
delete the text between the cursor and the motion's target.

Common motions with delete:

| Key | Motion |
| --- | --- |
| `w` | to the start of the next word |
| `b` | to the start of the current word |
| `e` | to the end of the current word |
| `j` | current line and n lines down |
| `k` | current line and n lines up |
| `0` | to the start of the line |
| `$` | to the end of the line |
| `gg` | to the first line |
| `G` | to the last line |
| `f` _char_ | through the next _char_ on the line |
| `t` _char_ | up to the next _char_ on the line |
| `F` _char_ | back to the previous _char_ on the line |
| `T` _char_ | back to just after the previous _char_ on the line |

A count before delete repeats the deletion: `2dd` deletes two lines.

## Yank

| Key | Copies to clipboard |
| --- | --- |
| `y` | the current selection |

Yank copies the current selection to the system clipboard. Make a selection with
`v` or `V`, then press `y` to copy it.
