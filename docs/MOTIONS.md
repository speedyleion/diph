# Motions

## Movement

| Key | Moves the cursor |
| --- | --- |
| `h`, `←` | left one character |
| `l`, `→` | right one character |
| `j`, `↓` | down one line |
| `k`, `↑` | up one line |
| `Ctrl+d` | down half a page |
| `Ctrl+u` | up half a page |
| `Ctrl+f` | down a page |
| `Ctrl+b` | up a page |
| `gg` | to the first line |
| `G` | to the last line |
| `^` | to the first non-blank character of the line |
| `$` | to the end of the line |
| `0` | to the first character of the line |
| `w` | forward one word |
| `b` | backward one word |
| `e` | forward one word end |
| `f` _char_ | onto the next _char_ on the line |
| `F` _char_ | onto the previous _char_ on the line |
| `t` _char_ | to just before the next _char_ on the line |
| `T` _char_ | to just after the previous _char_ on the line |
| `;` | repeats the last `f`, `F`, `t`, or `T` |
| `,` | repeats the last `f`, `F`, `t`, or `T` in the other direction |
| `zz` | to the center of the view |
| `zt` | to the top of the view |
| `zb` | to the bottom of the view |
| `Ctrl+w` `h` | to the left side |
| `Ctrl+w` `l` | to the right side |
| `Ctrl+w` `Ctrl+w` | to other side |

The view scrolls to keep the cursor in sight. A number typed before a
command repeats it: `10j` moves down ten lines. The number also picks the
line for `gg` and `G` (`5gg` jumps to line 5). `f`, `F`, `t`, and `T`
take the next character typed, and stay put when the line has no match
for it; `Escape` cancels them.
