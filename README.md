# ![TUT — Read text and EPUB in your terminal.](docs/images/tut-banner.webp)

[Install](#install-from-source) · [Usage](#usage) · [Resume](#resume-reading) ·
[Keys](#keys) · [Limits](#input-contract-and-limits)

Run `tut --resume book.epub` to pick up where you left off. Press
<kbd>t</kbd> to browse chapters, <kbd>Enter</kbd> to jump, and <kbd>q</kbd>
to save your place and quit. TUT also wraps text files and command output
to fit your terminal.

## Install from source

To install [TUT 0.1.0](https://github.com/m1ngsama/TUT/releases/tag/v0.1.0)
on Linux or macOS, you need Git and Rust 1.88.0 or newer.

```sh
git clone https://github.com/m1ngsama/TUT.git
cd TUT
git switch --detach v0.1.0
cargo install --path . --locked
tut docs/PROJECT.md
```

Press <kbd>Space</kbd> to turn the page. Type `/terminal` and press
<kbd>Enter</kbd> to highlight matches. Press <kbd>n</kbd> for the next
match or <kbd>q</kbd> to quit.

<details>
<summary>Watch the terminal demo</summary>

![TUT paging through docs/PROJECT.md and stepping through matches for “terminal”](docs/images/tut-reader.webp)

</details>

<details>
<summary>Install with Make to include the manual</summary>

Cargo installs only the executable. To install [tut(1)](docs/tut.1) as well,
run this command from the repository root instead of `cargo install`.

```sh
make install prefix="$HOME/.local"
```

You can override `prefix`, `exec_prefix`, `bindir`, `mandir`, and `DESTDIR`.
To remove both files, use the same settings with `make uninstall`.

</details>

## Usage

```sh
tut notes.txt
tut book.epub
git log --oneline | tut -
```

TUT reads UTF-8 text and DRM-free, reflowable EPUB 2 and EPUB 3 books.
It shows replacement characters for terminal control codes, ignores
scripts, and never fetches remote content.

Standard output must be a terminal. Opening a file also requires a
terminal on standard input.

When you pipe text into `tut -`, TUT reads keystrokes from `/dev/tty`.
It waits for EOF before opening a private snapshot of the input, so use
a command that finishes.

<details>
<summary>Command-line options and special filenames</summary>

<!-- BEGIN TUT HELP -->
```text
Usage: tut [OPTION]... FILE
Read UTF-8 text or EPUB books in the terminal.

  -h, --help     display this help and exit
  -V, --version  output version information and exit
      --resume   restore and save the reading position for a local file
      --log-file=FILE
                  append typed session events to FILE

With FILE -, read UTF-8 text from standard input.
Use -- before a FILE whose name begins with '-'.
For a file named '-', use ./-.
TUT_LOG_FILE is used when --log-file is not specified.

Report bugs to: https://github.com/m1ngsama/TUT/issues
TUT home page: https://github.com/m1ngsama/TUT
```
<!-- END TUT HELP -->

For example, run `tut -- -notes.txt` to open a file named `-notes.txt`.

</details>

## Resume reading

Run `tut --resume book.epub` each time you want to pick up where you left
off. The same option works with local text files. Press `q` to save the last
passage you saw. TUT finds that passage again even if the terminal width
changes. If the file changes or another file replaces it, TUT starts at the
usual opening position.

Without `--resume`, TUT neither reads nor writes saved positions. Standard
input always skips them. Interrupting a session leaves the previous position
intact. If you quit at the position where you started, TUT leaves any
progress saved by another window alone.

<details>
<summary>Where TUT saves your place and how to clear it</summary>

TUT keeps up to 128 file fingerprints and text offsets in
`$XDG_STATE_HOME/tut/positions`. If `XDG_STATE_HOME` is empty, unset, or
relative, TUT uses `$HOME/.local/state/tut/positions`. This private file
contains no paths, document text, searches, or session marks. TUT reports a
damaged file and leaves it intact. To clear all positions, close TUT and
remove the file.

</details>

## Keys

Press `F1` for a keyboard guide that fits the window. Try `12j` to move
down 12 lines or `5n` to jump forward five matches.

### Reading

| Key | Action |
| --- | --- |
| `j`, Down | Next visual line |
| `k`, Up | Previous visual line |
| Space, PageDown, `Ctrl-F` | Next page |
| `b`, PageUp, `Ctrl-B` | Previous page |
| `Ctrl-D`, `Ctrl-U` | Half page down or up |
| `g`, Home | Start of document |
| `G`, End | End of document |
| `[`, `]` | Previous or next EPUB section |
| `t` | Browse EPUB sections when the book has any |
| `ma` / `'a` | Set mark `a` or jump to it. Use any lowercase letter from a to z |
| `/` | Enter search |
| `n`, `N` | Next or previous match |
| `1`-`9999` before a relative motion | Repeat the motion |
| Backspace | Edit an active numeric prefix |
| Esc | Cancel a prefix or clear the committed search |
| `F1` | Open or close help |
| `q` | Quit |
| `Ctrl-C` | Interrupt |
| `Ctrl-Z` | Suspend through Unix job control |

Counts apply to lines, pages, half pages, EPUB sections, and matches.
Start with `1` through `9`. Later digits can include `0`. TUT ignores
any digit that would take the count above 9999.

### Session marks

Press `ma` to mark the top row and `'a` to return to it. After a jump to an
EPUB section or a search match, `ma` marks the destination even if earlier
text is visible. If you resize the window, TUT finds the row containing
the mark at the new width. The search stays active.

Esc cancels the prompt. Reusing a letter replaces its mark. The 26 marks
work with files and standard input and disappear when you quit.

### EPUB sections

The title, status line, and keyboard hints align with the reading column.
When sections are available, the reading hints include `t`.
Press `t` while reading to select a section by title. The list opens at the
current section, or the first entry if you are reading the front matter.
A `>` pointer and reverse video mark the selected title.
Use `j` and `k` or the arrow keys to move, PageDown and PageUp to page,
and `g` or `G` to reach the first or last entry. Press Enter to jump.
Esc or `t` returns to your place. Both actions preserve the search query.

The list shows up to 4096 sections in reading order. It uses the same
destinations as `[` and `]`, so it can omit entries from the original
table of contents that have no corresponding text.

### Search input

| Key | Action |
| --- | --- |
| Text | Add to the query. `q` types a letter in this mode |
| Backspace | Remove the previous grapheme |
| Up | Recall the committed query when the draft is empty |
| `Ctrl-U` | Clear the draft |
| Enter | Search for the draft text or clear the search if the draft is empty |
| Esc | Cancel the draft and retain committed search |
| `F1` | Open help without losing the draft |
| `Ctrl-C` | Interrupt |

Search is literal, case-sensitive, non-overlapping, and limited to 4096 UTF-8
bytes. `n` and `N` wrap around the document. Up does nothing when the draft is
nonempty, and TUT does not maintain a multi-entry search history. Help opened
from search input closes only with Esc or `F1`.

In an EPUB, the search draft starts at the left edge of the reading column.
Long drafts show the most recent text. Progress and section details appear
on the right when space allows. Matches use reverse video. The current
match also has an underline and bold text, even inside a heading.

## Input contract and limits

TUT is under active development and is not yet a complete replacement for `less`.
It reads files up to 32 MiB in a terminal at least 16 columns by 4 rows.
It doesn't follow growing files, switch documents, or support regular
expressions, mouse input, or configuration files.

<details>
<summary>File sizes, text handling, and terminal limits</summary>

| Property | Current behavior |
| --- | --- |
| Input | One regular UTF-8 text or `.epub` file, or one finite UTF-8 standard-input snapshot |
| Text encoding | Valid UTF-8. TUT hides an initial byte order mark |
| Maximum input size | 32 MiB, including EPUB archives and standard input |
| EPUB expansion | 4096 entries, 8 MiB per entry, and 256 MiB total |
| EPUB linear spine | Source content across all linear-spine chapters is limited to 128 MiB combined |
| EPUB projected text | The UTF-8 text produced from an EPUB is limited to 32 MiB |
| Layout | Unicode-aware soft wrap. EPUB columns are centered and capped at 80 cells |
| Chinese punctuation | Soft wrapping keeps common opening marks such as `《` with the next character and closing marks such as `，。！？》` with the previous one when they fit |
| Nonbreaking spaces | Prefer an earlier ordinary space to breaking at U+00A0 or U+202F. Either can still end a line when no other space is available |
| Line endings | LF, CRLF, and CR are recognized |
| Tabs | Expanded to four-column tab stops |
| Control sequences | TUT displays control and bidirectional formatting characters without applying them |
| Oversized graphemes | A grapheme over 1024 UTF-8 bytes is replaced safely |
| Opened file mutation | Fingerprint changes are reported as an error |
| Minimum terminal | 16 columns by 4 rows for the reader view |
| Terminal frames | Two cell buffers and heap symbols share a 64 MiB budget |
| Tested systems | Linux and macOS |

Windows is not supported. Other Unix systems may work, but are not currently
covered by the terminal and signal test matrix.

</details>

<details>
<summary>How TUT reads EPUB files and finds chapters</summary>

TUT recognizes the `.epub` extension regardless of case.
To read a plain UTF-8 file with that extension, use `tut - < file.epub`.
TUT extracts paragraphs, lists, table cells, preformatted text, captions, and
useful image descriptions from the book's XHTML.

By default, books open at their first heading. Press `g` to see any earlier text.
The `[` and `]` keys follow the EPUB 2 NCX or EPUB 3 navigation document.
TUT uses XHTML headings only if it finds no usable navigation entries.
If the book omits chapters from its navigation, use `/` to search for a
chapter title. After a search jump, the status line and section keys follow
the section containing the match, even after a resize. Scroll manually or
clear the search to use the section at the top of the screen again.

The reader follows only the linear spine. It does not render CSS, bitmap
images, fixed-layout pages, fonts, or DRM-protected content. Links in the
text are inactive.

To read other formats, convert them to finite UTF-8 text and pipe the result
to `tut -`.

</details>

## Session logging

TUT logs sessions only when you set `--log-file` or `TUT_LOG_FILE`. The
command-line option takes precedence. TUT appends a schema marker, aggregate
source size and runtime metrics, and the session outcome. Logs exclude
document content, filenames, search queries, and keystrokes.

New logs are created with owner-only permissions. Existing logs must be regular
files with no group or other permissions. Keep the log separate from the input
document, standard streams, and the positions file, even without `--resume`.

The session summary records how reading ended. TUT saves progress after
closing the log and restoring signal handlers. Check the exit status for
errors during these final steps.

## Development

[![CI](https://github.com/m1ngsama/TUT/actions/workflows/ci.yml/badge.svg)](https://github.com/m1ngsama/TUT/actions/workflows/ci.yml)

To build from `main`, skip the `git switch` step in the
[installation instructions](#install-from-source).
The [contributing guide](CONTRIBUTING.md) covers the toolchain and
`cargo-audit`. The [project principles](docs/PROJECT.md) explain how TUT
restores the terminal and keeps layout and search interruptible.

Run the local checks from the repository root.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-targets --locked
cargo audit --file Cargo.lock
make distcheck
```

CI tests the current toolchain and Rust 1.88.0 on Ubuntu, plus the current
toolchain on macOS.

See the [changelog](CHANGELOG.md) for upgrade notes. The terminal reader
starts at `v0.0.2`. The `v0.0.1`, `v2`, and date or hash tags belong to
an earlier browser project.

## Reporting problems

Report reproducible bugs and focused feature proposals through
[GitHub Issues](https://github.com/m1ngsama/TUT/issues). For a vulnerability or
other security-sensitive report, follow [SECURITY.md](SECURITY.md) instead of
opening a public issue.

## License

TUT is independent free software released under the [MIT License](LICENSE). It
takes inspiration from established Unix and GNU tools but is not affiliated
with the GNU Project.
