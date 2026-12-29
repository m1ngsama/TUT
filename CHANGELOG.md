# Changelog

This file records user-visible changes to the current TUT terminal reader.

The repository contains older tags from an earlier terminal-browser project.
The reader's current version line begins with `v0.0.2`; the historical `v2.0.0`
tag does not describe the present program or its compatibility.

## Unreleased

## 0.1.0 - 2026-12-29

### Changed

- TUT now treats files with the `.epub` extension as books regardless of case.
  To read plain UTF-8 text with that extension, use `tut - < file.epub`.
- Rust callers that match every variant of `tut::LoadError` or `tut::TutError`
  must handle the new EPUB loading errors and
  `TutError::TerminalFrameSymbolBudgetExceeded`, respectively.
- TUT now handles Unix terminal input, raw mode, and screen updates directly.
- Security audits run on pull requests, pushes to `main`, and manual requests.

### Added

- Open a DRM-free, reflowable EPUB 2 or EPUB 3 book with `tut book.epub`.
  TUT displays the main reading order in a centered column up to 80 cells
  wide. It preserves headings, lists, tables, preformatted text, and image
  descriptions.
- Press `t` to browse sections by title, Enter to jump, or Esc to return
  without clearing the search. Press `[` or `]` to move between sections.
  TUT uses the book's navigation entries when available and falls back to
  XHTML headings.
- Set a session mark with `ma` and return with `'a`. Use any lowercase
  letter from a to z. Marks follow the text when the window changes size.
- Run `tut --resume FILE` to save your place on normal exit and return to
  it next time. TUT skips saved positions for standard input and whenever
  you omit `--resume`. Closing an idle window preserves progress saved by
  another window.

### Fixed

- Soft wrapping keeps common Chinese opening and closing punctuation
  with adjacent text when it fits. Ordinary spaces take precedence over
  nonbreaking spaces when choosing a line break.
- Resizing the terminal and changing it back keeps your place in a long
  line. Near the end of a book, scrolling up from a section heading now
  moves by the requested number of rows.
- After a search jump, the status line and section keys follow the match
  even when the top of the screen shows the previous section. After a
  jump to a mark or a saved passage, `[` goes to the previous section.
- EPUB search drafts keep the latest text visible in narrow windows and
  survive a resize. The underline follows the current match in headings.
- F1 help adapts to narrow windows. EPUB keyboard hints align with the
  reading column and show `t` when the book has sections.
- Pressing the terminal's suspend key now restores the terminal before TUT
  stops. TUT redraws the screen when you resume it.
- Heap-backed terminal cell symbols now share the 64 MiB terminal buffer
  budget. TUT rejects frames that exceed the budget before displaying them.
- Repeated calls to `tut::run` can read from a new terminal after the old
  one closes. A hangup on Linux no longer turns EOF into a cleanup error.
- CSI-u and Kitty keyboard events now preserve shifted and Caps Lock ASCII
  letters, distinguish command modifiers, and retain numeric prefixes
  across separately reported modifier presses.
- TUT ignores cursor and mouse reports with zero coordinates without
  overflowing during input parsing.
- TUT checks the session log path before opening it and checks the open
  file again before writing. Keep logs separate from the input, standard
  streams, and the positions file, even without `--resume`.

### Security

- The lockfile now selects `rustix` 1.1.6, which fixes
  [RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486.html).
- EPUB support uses `zip` 9.7.3. Earlier development builds used 8.6.0,
  affected by RUSTSEC-2026-0367, 0368, 0429, 0546 and 0548.

## 0.0.5 - 2026-08-11

### Added

- An in-application F1 help screen that can be opened while reading or entering
  a search and returns to the previous mode without losing the search draft.
- Static pending-screen feedback while the first view, a reflow, or a jump to
  the document end is being prepared.
- Responsive footer hints for 16-, 20-, 40-, and 80-column terminal layouts.
- Exact `TOP`, `END`, and `ALL` viewport boundary markers.
- Bounded numeric prefixes, up to 9999, for relative row, page, half-page, and
  search-match movement.
- Search-draft recall with Up and whole-draft clearing with Ctrl-U.
- Added the README, tut(1) manual, project principles, contribution and
  security guidance, and automated documentation-contract checks.

### Changed

- Long search drafts keep the most recently entered text visible.
- Adjacent viewport movement reuses validated cached row frontiers instead of
  repeatedly projecting the full screen.
- Make installation, verification, distribution checks, and uninstallation now
  include the tut(1) manual page.

See the [v0.0.5 release notes][v0.0.5] for the complete release description.

## 0.0.4 - 2026-08-11

- Made viewport location, rendering, and visible-search highlighting
  incremental and preemptible.
- Bounded Unix terminal parser sequences and retained event state through a
  pinned crossterm maintenance fork.
- Added deterministic terminal EOF/HUP handling and restoration coverage.
- Hardened controlling-TTY input, nested-session rejection, job control, signal
  restoration, and input/log path separation.
- Added current and minimum-supported Rust CI, overflow-checked release tests,
  package verification, installation checks, and a verified signed release tag.

See the [v0.0.4 release notes][v0.0.4] for the complete release description.

## 0.0.3 - 2026-08-11

- Added finite standard-input snapshots while interactive commands remain on
  the controlling terminal.
- Added private typed session logs with fixed-size aggregate runtime summaries.
- Strengthened terminal restoration across quit, termination signals, and
  SIGTSTP/SIGCONT job control.
- Bounded terminal geometry, rendering, indexes, caches, and background work,
  while preserving Rust 1.88 as the minimum supported version.

See the [v0.0.3 release notes][v0.0.3] for the complete release description.

## 0.0.2 - 2026-08-10

- Rebuilt TUT as a local plain-text terminal reader with bounded positional
  file I/O and opened-file change detection.
- Added cooperative viewport location, search indexing, Unicode grapheme
  layout, terminal-control sanitization, and fair background scheduling.
- Added GNU-style command-line behavior and terminal/job-control restoration.
- Added source-package installation checks on Linux, alongside Linux and macOS
  test coverage.

See the [v0.0.2 release notes][v0.0.2] for the complete release description.

[v0.0.5]: https://github.com/m1ngsama/TUT/releases/tag/v0.0.5
[v0.0.4]: https://github.com/m1ngsama/TUT/releases/tag/v0.0.4
[v0.0.3]: https://github.com/m1ngsama/TUT/releases/tag/v0.0.3
[v0.0.2]: https://github.com/m1ngsama/TUT/releases/tag/v0.0.2
