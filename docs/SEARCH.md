# Search

Searches look only in the side with the cursor, and wrap around at the
start and end of its text.

| Key | Moves the cursor |
| --- | --- |
| `/` | to the next match of the text typed after it |
| `?` | to the previous match of the text typed after it |
| `*` | to the next match of the word under the cursor |
| `#` | to the previous match of the word under the cursor |
| `n` | to the next match of the last search, in its direction |
| `N` | to the next match of the last search, in the other direction |

`*` and `#` search for the word under the cursor, or for the first word
after the cursor on its line. A word of letters, digits, and underscores
matches only where it is a whole word: `foo` does not match in `foobar`.
Matches are case-sensitive. A number typed before a key skips that many
matches: `3*` moves to the third match.

`/` and `?` open a prompt in the status bar. Enter searches for the typed
text, which matches anywhere, including inside words. Enter with no text
repeats the last search in the prompt's direction. Escape, or Backspace
with no text, closes the prompt without searching.

Each search highlights its matches in the side with the cursor. `Escape` in
normal mode stops highlighting them, until the next search or `n` or `N`.
