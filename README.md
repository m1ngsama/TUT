# TUT

[![CI](https://github.com/m1ngsama/TUT/actions/workflows/ci.yml/badge.svg)](https://github.com/m1ngsama/TUT/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

TUT is a focused document reader for Unix terminals.

![TUT reading docs/PROJECT.md: paging, then searching for "terminal" with matches highlighted](docs/images/tut-reader.webp)

It reads one finite UTF-8 text document or reflowable EPUB book, presents it
safely, and gets out of the way. TUT does not edit content, interpret document
control sequences, fetch remote resources, or execute book scripts. Other
programs compose with TUT through standard input.

TUT is under active pre-1.0 development. The current product is deliberately
narrow: a reliable local reader, not yet a complete replacement for `less`.

## What it provides

- UTF-8 and Unicode-grapheme-aware display with automatic soft wrapping.
- EPUB 2 and EPUB 3 main-reading-order projection for DRM-free reflowable books.
- Vim- and pager-style line, page, half-page, and document navigation.
- Exact, case-sensitive literal search with highlighting and match navigation.
- Bounded numeric prefixes such as `12j`, `3 Space`, and `5n`.
- Responsive status information, exact `TOP`/`END`/`ALL` markers, and F1 help.
- Incremental layout, indexing, rendering, and search work so input and signals
  remain observable during expensive operations.
- Explicit handling of terminal resize, suspension, continuation, EOF, HUP,
  interrupts, and terminal restoration.
- Safe projection of control and bidirectional-formatting characters instead
  of executing or invisibly applying them.
- Optional local session metrics that exclude document text, queries, paths,
  and individual keys.

TUT follows the Unix idea of doing one job well. Its product and engineering
contract is described in [the project principles](docs/PROJECT.md).

## Install from source

TUT currently targets Linux and macOS. Building requires Git and Rust 1.88.0
or newer.

```sh
git clone https://github.com/m1ngsama/TUT.git
cd TUT
cargo install --path . --locked
```

The repository also provides GNU-style Make targets:

```sh
make
make install prefix="$HOME/.local"
```

The Make path installs both the executable and [tut(1)](docs/tut.1); the Cargo
command installs only the executable. `prefix`, `exec_prefix`, `bindir`,
`mandir`, and `DESTDIR` may be overridden. Use the same prefix with
`make uninstall` to remove the installed files.

## Usage

Read a regular file:

```sh
tut notes.txt
```

Read an EPUB book:

```sh
tut book.epub
```

Read finite output from another Unix program:

```sh
rg --color=never 'pattern' . | tut -
gzip -cd archive.txt.gz | tut -
```

When content comes from a pipe, TUT reads commands from the controlling
terminal through `/dev/tty`. Standard input is validated and buffered to a
private snapshot through EOF before the interface opens; TUT is not a live
stream follower.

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

Use `-` as `FILE` to read standard input. Use `--` before a filename beginning
with `-`; use `./-` to open a file literally named `-`.

`TUT_LOG_FILE` is an alternative to `--log-file`; the command-line option wins
when both are set.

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

TUT keeps up to 128 file fingerprints and text offsets in
`$XDG_STATE_HOME/tut/positions`. If `XDG_STATE_HOME` is empty, unset, or
relative, TUT uses `$HOME/.local/state/tut/positions`. This private file
contains no paths, document text, searches, or session marks. TUT reports a
damaged file and leaves it intact. To clear all positions, close TUT and
remove the file.

## Keys

Press `F1` for a keyboard guide. It uses shorter descriptions in narrow
windows and shows the full guide when both the width and height allow.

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
| `ma` / `'a` | Set mark a or jump to it. Use any lowercase letter from a to z |
| `/` | Enter search |
| `n`, `N` | Next or previous match |
| `1`-`9999` before a relative motion | Repeat the motion |
| Backspace | Edit an active numeric prefix |
| Esc | Cancel a prefix or clear the committed search |
| `F1` | Open or close help |
| `q` | Quit |
| `Ctrl-C` | Interrupt |
| `Ctrl-Z` | Suspend through Unix job control |

Counts apply to line, page, half-page, EPUB-section, and match movement. A count
starts with `1`-`9`; subsequent digits may include `0`. A digit that would raise
the count above 9999 is rejected while the existing prefix is preserved.

### Session marks

Press `m` and a lowercase letter to mark the top row, then press `'` and the
same letter to return. An EPUB section jump or search jump marks the
destination even when earlier text is visible. TUT finds the row containing
the mark at the current width and puts it at the top. The search stays active.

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
| Text | Extend the draft query; `q` is text in this mode |
| Backspace | Remove the previous grapheme |
| Up | Recall the committed query when the draft is empty |
| `Ctrl-U` | Clear the draft |
| Enter | Apply the draft; an empty draft clears committed search |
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

| Property | Current behavior |
| --- | --- |
| Input | One regular UTF-8 text or `.epub` file, or one finite UTF-8 standard-input snapshot |
| Text encoding | Valid UTF-8; an initial UTF-8 BOM is accepted and hidden |
| Maximum input size | 32 MiB, including EPUB archives and standard input |
| EPUB expansion | 4096 entries, 8 MiB per entry, and 256 MiB total |
| EPUB linear spine | Source content across all linear-spine chapters is limited to 128 MiB combined |
| EPUB projected text | The UTF-8 text produced from an EPUB is limited to 32 MiB |
| Layout | Automatic soft wrap; EPUB reading columns are centered and capped at 80 cells |
| Chinese punctuation | Soft wrapping keeps common opening marks such as `《` with the next character and closing marks such as `，。！？》` with the previous one when they fit |
| Nonbreaking spaces | Prefer an earlier ordinary space to breaking at U+00A0 or U+202F. Either can still end a line when no other space is available |
| Line endings | LF, CRLF, and CR are recognized |
| Tabs | Expanded to four-column tab stops |
| Control sequences | Displayed inertly; ANSI styling is not interpreted |
| Oversized graphemes | A grapheme over 1024 UTF-8 bytes is replaced safely |
| Opened file mutation | Fingerprint changes are reported as an error |
| Minimum terminal | 16 columns by 4 rows for the reader view |
| Terminal frames | Two cell buffers and heap symbols share a 64 MiB budget |
| Tested systems | Linux and macOS |

Windows is not supported. Other Unix systems may work, but are not currently
covered by the terminal and signal test matrix.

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

TUT does not currently follow or reload growing files, switch between multiple
documents, run regular-expression searches, or provide mouse and configuration
systems. Convert formats other than EPUB to finite UTF-8 text before piping
them to TUT.

## Session logging

Session logging is disabled unless `--log-file` or `TUT_LOG_FILE` is supplied.
The log is opened in append mode and contains a schema marker, aggregate source
size and runtime metrics, and the session outcome. It does not contain document
content, filenames, search queries, or keystrokes.

New logs are created with owner-only permissions. Existing logs must be regular
files with no group or other permissions. Keep the log separate from the input
document, standard streams, and the positions file, even without `--resume`.

The session summary records how reading ended. TUT saves progress after
closing the log and restoring signal handlers. Check the exit status for
errors during these final steps.

## Development

The normal local checks mirror the CI gates:

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-targets --locked
cargo audit --file Cargo.lock
make distcheck
```

CI exercises the current toolchain and Rust 1.88.0 on Ubuntu, plus the current
toolchain on macOS. See [CONTRIBUTING.md](CONTRIBUTING.md) before proposing a
change and [CHANGELOG.md](CHANGELOG.md) for user-visible release history.

The terminal-reader product starts at `v0.0.2` and uses the `0.0.x` version
line. The older `v0.0.1`, `v2`, and date/hash tags belong to an earlier
browser-oriented project and are retained only as repository history; they do
not describe this program's compatibility or maturity.

## Reporting problems

Report reproducible bugs and focused feature proposals through
[GitHub Issues](https://github.com/m1ngsama/TUT/issues). For a vulnerability or
other security-sensitive report, follow [SECURITY.md](SECURITY.md) instead of
opening a public issue.

## License

TUT is independent free software released under the [MIT License](LICENSE). It
takes inspiration from established Unix and GNU tools but is not affiliated
with the GNU Project.
