use std::{fmt::Write as _, num::NonZeroU16};

use ratatui::{
    Frame,
    buffer::{Buffer, CellDiffOption},
    layout::Rect,
    style::{Modifier, Style},
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    app::{
        BookState, Highlight, MIN_TERMINAL_COLUMNS, MIN_TERMINAL_ROWS, MarkCommand, MarkStatus,
        MatchCursor, PendingState, RenderProjectionKind, RenderRow, RenderRowsView, RenderSpan,
        RenderState, RepeatStatus, SearchStatus, ViewActivity, ViewState, ViewportBoundary,
    },
    document::{BookHeading, BookSection},
    error::{TutError, sanitize_text},
    layout::{ContentWidth, DisplayAtoms, DisplayColumn},
    tui::FrameSymbolMeter,
};

const PENDING_MESSAGE: &str = "Preparing view…";
const HELP_TITLE: &str = "TUT keyboard help";

#[derive(Clone, Copy)]
struct CopyTier {
    min_columns: u16,
    text: &'static str,
}

const READER_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 80,
        text: "q quit  F1 help  / search  j/k lines  Space/b pages  n/N matches  1-9 counts",
    },
    CopyTier {
        min_columns: 40,
        text: "q quit  F1 help  / search  j/k  Space/b",
    },
    CopyTier {
        min_columns: 20,
        text: "q quit  F1 help  /",
    },
    CopyTier {
        min_columns: 16,
        text: "q quit  F1 help",
    },
];
const COMMITTED_SEARCH_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 80,
        text: "Esc clear search  n/N matches  q quit  F1 help  / new search  1-9 counts",
    },
    CopyTier {
        min_columns: 40,
        text: "Esc clear  n/N matches  q quit  F1 help",
    },
    CopyTier {
        min_columns: 20,
        text: "Esc clear q quit n/N",
    },
    CopyTier {
        min_columns: 16,
        text: "Esc clear q quit",
    },
];
const BOOK_READER_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 72,
        text: "q quit  F1 help  / search  t sections  [ ] prev/next  j/k  Space/b pages",
    },
    CopyTier {
        min_columns: 36,
        text: "q quit F1 help / search t sections",
    },
    CopyTier {
        min_columns: 20,
        text: "q quit F1 t list /",
    },
    CopyTier {
        min_columns: 16,
        text: "q quit F1 t list",
    },
];
const BOOK_COMMITTED_SEARCH_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 72,
        text: "Esc clear  n/N matches  / search  t sections  [ ] prev/next  q quit  F1",
    },
    CopyTier {
        min_columns: 36,
        text: "Esc clear n/N t list [ ] q quit F1",
    },
    CopyTier {
        min_columns: 20,
        text: "Esc clear n/N t q F1",
    },
    CopyTier {
        min_columns: 16,
        text: "Esc n/N t list q",
    },
];
const SEARCH_INPUT_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 80,
        text: "Esc cancel Enter Backspace Up recall Ctrl-U clear F1 help Ctrl-C interrupt",
    },
    CopyTier {
        min_columns: 40,
        text: "Esc cancel Enter Up recall Ctrl-U clear",
    },
    CopyTier {
        min_columns: 20,
        text: "Esc cancel  Enter F1",
    },
    CopyTier {
        min_columns: 16,
        text: "Esc cancel Enter",
    },
];
const READER_HELP_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 80,
        text: "Esc/q/F1 close help  Ctrl-C interrupt",
    },
    CopyTier {
        min_columns: 40,
        text: "Esc/q/F1 close help  Ctrl-C interrupt",
    },
    CopyTier {
        min_columns: 20,
        text: "Esc/q/F1 close help",
    },
    CopyTier {
        min_columns: 16,
        text: "Esc/q/F1 close",
    },
];
const SEARCH_HELP_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 80,
        text: "Esc/F1 close help  Ctrl-C interrupt",
    },
    CopyTier {
        min_columns: 40,
        text: "Esc/F1 close help  Ctrl-C interrupt",
    },
    CopyTier {
        min_columns: 20,
        text: "Esc/F1 close help",
    },
    CopyTier {
        min_columns: 16,
        text: "Esc/F1 close",
    },
];
const TINY_COPY: &[CopyTier] = &[
    CopyTier {
        min_columns: 80,
        text: "terminal too small  resize  q quit  Ctrl-C interrupt",
    },
    CopyTier {
        min_columns: 40,
        text: "terminal too small  resize  q quit",
    },
    CopyTier {
        min_columns: 14,
        text: "resize  q quit",
    },
    CopyTier {
        min_columns: 8,
        text: "resize q",
    },
    CopyTier {
        min_columns: 6,
        text: "resize",
    },
    CopyTier {
        min_columns: 1,
        text: "q",
    },
];
const NARROW_HELP: &[&str] = &[
    "1-9 + j/k repeat",
    "/ search",
    "n/N next/prev",
    "j/k down/up",
    "Space/b pages",
    "g/G start/end",
    "^D/^U half page",
    "Esc clear search",
    "ma set  'a jump",
    "q quit reader",
    "Ctrl-C interrupt",
];
const SHORT_HELP: &[&str] = &[
    "1-9  repeat a motion",
    "/ search  Up recall",
    "n/N  next/prev match",
    "j/k  line down/up",
    "Space/b  page down/up",
    "g/G  start/end",
    "Ctrl-D/U  half page",
    "Esc  clear search",
    "ma set  'a jump  a-z",
    "q    quit reader",
    "Ctrl-C  interrupt",
];
const COMPACT_HELP: &[&str] = &[
    "1-9 + j/k/page/n/N    repeat relative",
    "/ search  Up recall  Ctrl-U clear",
    "n/N                   next/previous match",
    "j/k or Up/Down        move by line",
    "Space/b or PgDn/PgUp  move by page",
    "g/G or Home/End       document ends",
    "Ctrl-D/Ctrl-U         move by half page",
    "Esc                   cancel or clear search",
    "ma / 'a               set / jump to mark a-z",
    "q quits reader        Ctrl-C interrupts",
];
const FULL_HELP: &[&str] = &[
    "Navigation",
    "  1-9 then relative motion repeats it",
    "  j / Down             next line",
    "  k / Up               previous line",
    "  Space / PageDown     next page",
    "  b / PageUp           previous page",
    "  Ctrl-F / Ctrl-B      next / previous page",
    "  Ctrl-D / Ctrl-U      half page down / up",
    "  g / Home             document start",
    "  G / End              document end",
    "Search",
    "  /                    enter search",
    "  Up                   recall current query",
    "  Ctrl-U               clear search draft",
    "  Enter                apply search",
    "  Esc                  cancel or clear search",
    "  n / N                next / previous match",
    "General",
    "  ma / 'a              set / jump to mark a-z",
    "  F1                   open / close help",
    "  q  quit reader       Ctrl-C  interrupt",
];
const BOOK_COMPACT_HELP: &str = "[/] sections           previous / next";
const BOOK_FULL_HELP: &str = "  [/]                  previous / next section";
const BOOK_FULL_HELP_INDEX: usize = 10;
const SECTIONS_FOOTER: &[CopyTier] = &[
    CopyTier {
        min_columns: 60,
        text: "j/k move  PgUp/PgDn page  g/G ends  Enter jump  Esc back",
    },
    CopyTier {
        min_columns: 30,
        text: "j/k move  Enter jump  Esc back",
    },
    CopyTier {
        min_columns: 16,
        text: "j/k  Enter  Esc",
    },
];

pub(super) fn render(
    frame: &mut Frame<'_>,
    state: &ViewState<'_>,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let area = frame.area();
    if area.width < MIN_TERMINAL_COLUMNS || area.height < MIN_TERMINAL_ROWS {
        render_projected_line(
            frame.buffer_mut(),
            Rect::new(area.x, area.y, area.width, area.height.min(1)),
            pick_copy(area.width, TINY_COPY),
            symbols,
        )?;
        return Ok(());
    }

    match state {
        ViewState::Reader(state) => render_reader(frame, state, symbols),
        ViewState::Pending(state) => render_pending(frame, state, symbols),
        ViewState::Help { q_closes, book } => render_help(frame, *q_closes, *book, symbols),
        ViewState::Sections { sections, selected } => {
            render_sections(frame, sections, *selected, symbols)
        }
    }
}

fn render_reader(
    frame: &mut Frame<'_>,
    state: &RenderState<'_>,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let area = frame.area();
    let content = centered_column(area, state.body_width);
    let header_text = view_header_text(state.filename, state.path, state.book, content.width)?;
    let status_text = status_text(state, content.width)?;
    let body_height = area.height - 3;
    let header = Rect::new(content.x, area.y, content.width, 1);
    let body = Rect::new(content.x, area.y + 1, content.width, body_height);
    let status = Rect::new(content.x, area.y + 1 + body_height, content.width, 1);

    render_projected_line(frame.buffer_mut(), header, &header_text, symbols)?;
    render_body(
        frame.buffer_mut(),
        body,
        state.rows,
        state.book.map_or(&[], |book| book.heading_ranges),
        symbols,
    )?;
    if matches!(
        state.activity,
        Some(ViewActivity::Mark(MarkStatus::Prompt(_)))
    ) {
        let prompt = Style::default().add_modifier(Modifier::BOLD);
        render_styled_line(frame.buffer_mut(), status, &status_text, prompt, symbols)?;
        let row = Rect::new(content.x, content.bottom() - 1, content.width, 1);
        return render_projected_line(frame.buffer_mut(), row, "Esc cancel", symbols);
    }
    render_projected_line(frame.buffer_mut(), status, &status_text, symbols)?;
    render_footer(
        frame.buffer_mut(),
        content,
        state.book,
        state.status,
        symbols,
    )
}

fn render_pending(
    frame: &mut Frame<'_>,
    state: &PendingState<'_>,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let area = frame.area();
    let content = centered_column(area, state.body_width);
    let header_text = view_header_text(state.filename, state.path, state.book, content.width)?;
    let status_text = pending_status_text(state.status, state.repeat, content.width)?;
    let body_height = area.height - 3;
    let header = Rect::new(content.x, area.y, content.width, 1);
    let body = Rect::new(content.x, area.y + 1, content.width, body_height);
    let status = Rect::new(content.x, area.y + 1 + body_height, content.width, 1);

    render_projected_line(frame.buffer_mut(), header, &header_text, symbols)?;
    render_centered_line(frame.buffer_mut(), body, PENDING_MESSAGE, symbols)?;
    render_projected_line(frame.buffer_mut(), status, &status_text, symbols)?;
    render_footer(
        frame.buffer_mut(),
        content,
        state.book,
        state.status,
        symbols,
    )
}

fn render_footer(
    buffer: &mut Buffer,
    content: Rect,
    book: Option<BookState<'_>>,
    status: SearchStatus<'_>,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let sections = book.is_some_and(|book| book.section_total != 0);
    let text = view_footer_for(status, sections, content.width);
    let row = Rect::new(content.x, content.bottom() - 1, content.width, 1);
    render_projected_line(buffer, row, text, symbols)
}

fn centered_column(area: Rect, width: u16) -> Rect {
    let width = width.min(area.width);
    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y,
        width,
        area.height,
    )
}

fn pick_copy(columns: u16, tiers: &[CopyTier]) -> &'static str {
    tiers
        .iter()
        .find(|tier| columns >= tier.min_columns)
        .map_or("", |tier| tier.text)
}

fn footer_for(status: SearchStatus<'_>, columns: u16) -> &'static str {
    match status {
        SearchStatus::None => pick_copy(columns, READER_FOOTER),
        SearchStatus::Committed { .. } => pick_copy(columns, COMMITTED_SEARCH_FOOTER),
        SearchStatus::Draft { .. } => pick_copy(columns, SEARCH_INPUT_FOOTER),
    }
}

fn view_footer_for(status: SearchStatus<'_>, sections: bool, columns: u16) -> &'static str {
    if !sections || matches!(status, SearchStatus::Draft { .. }) {
        return footer_for(status, columns);
    }
    match status {
        SearchStatus::None => pick_copy(columns, BOOK_READER_FOOTER),
        SearchStatus::Committed { .. } => pick_copy(columns, BOOK_COMMITTED_SEARCH_FOOTER),
        SearchStatus::Draft { .. } => unreachable!("draft footer returned above"),
    }
}

fn render_sections(
    frame: &mut Frame<'_>,
    sections: &[BookSection],
    selected: usize,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let area = frame.area();
    let buffer = frame.buffer_mut();
    let header = Rect::new(area.x, area.y, area.width, 1);
    let footer = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let mut title = String::new();
    title
        .try_reserve_exact(32)
        .map_err(|_| TutError::Allocation("section list title"))?;
    write!(title, "{}/{}", selected + 1, sections.len())
        .expect("reserved String formatting is infallible");
    let label = if title.len() + "Sections  ".len() <= usize::from(area.width) {
        "Sections  "
    } else {
        "Sec  "
    };
    title.insert_str(0, label);
    render_projected_line(buffer, header, &title, symbols)?;

    let visible = usize::from(area.height - 2);
    let first = selected
        .saturating_sub(visible / 2)
        .min(sections.len().saturating_sub(visible));
    for (index, y) in (first..sections.len()).zip(area.y + 1..footer.y) {
        let section = &sections[index];
        let style = if index == selected {
            render_projected_line(buffer, Rect::new(area.x, y, 1, 1), ">", symbols)?;
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default()
        };
        let indent = 2 + 2 * u16::from((section.level() - 1).min(3));
        let row = Rect::new(area.x + indent, y, area.width - indent, 1);
        let text = ellipsize_end(&sanitize_text(section.title()), row.width)?;
        render_styled_line(buffer, row, &text, style, symbols)?;
    }
    render_projected_line(
        buffer,
        footer,
        pick_copy(area.width, SECTIONS_FOOTER),
        symbols,
    )
}

fn render_help(
    frame: &mut Frame<'_>,
    q_closes: bool,
    book: bool,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let area = frame.area();
    let title = Rect::new(area.x, area.y, area.width, 1);
    let footer = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let body_height = area.height - 2;
    let full = area.width >= 46 && usize::from(body_height) >= FULL_HELP.len() + usize::from(book);
    let (lines, section_index, section_help) = match area.width {
        _ if full => (FULL_HELP, BOOK_FULL_HELP_INDEX, BOOK_FULL_HELP),
        44.. => (COMPACT_HELP, 0, BOOK_COMPACT_HELP),
        24.. => (SHORT_HELP, 0, "[ ]  prev/next section"),
        _ => (NARROW_HELP, 0, "[/] sections"),
    };

    let help_title = match (book, area.width) {
        (false, 16) => "TUT keyboard",
        (false, _) => HELP_TITLE,
        (true, 29..) => "TUT keyboard help  t sections",
        (true, _) => "Help  t sections",
    };
    render_projected_line(frame.buffer_mut(), title, help_title, symbols)?;
    let (before, after) = lines.split_at(section_index);
    let guide = before
        .iter()
        .copied()
        .chain(book.then_some(section_help))
        .chain(after.iter().copied());
    for (line, y) in guide.zip(area.y + 1..footer.y) {
        let style = if full && !line.starts_with(' ') {
            Style::default().add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        render_styled_line(
            frame.buffer_mut(),
            Rect::new(area.x, y, area.width, 1),
            line,
            style,
            symbols,
        )?;
    }
    let footer_text = pick_copy(
        area.width,
        if q_closes {
            READER_HELP_FOOTER
        } else {
            SEARCH_HELP_FOOTER
        },
    );
    render_projected_line(frame.buffer_mut(), footer, footer_text, symbols)
}

fn render_body(
    buffer: &mut Buffer,
    area: Rect,
    rows: RenderRowsView<'_>,
    heading_ranges: &[BookHeading],
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let mut highlights = rows.highlight_cursor();
    let mut headings = HeadingCursor::new(heading_ranges);
    for (relative_y, row) in rows.iter().take(usize::from(area.height)).enumerate() {
        let y = area.y + u16::try_from(relative_y).expect("visible row count fits terminal height");
        let heading_level = headings.level_for(row);
        write_render_row(
            buffer,
            area,
            y,
            row,
            heading_level,
            &mut highlights,
            symbols,
        )?;
    }
    Ok(())
}

struct HeadingCursor<'a> {
    ranges: &'a [BookHeading],
    index: usize,
}

impl<'a> HeadingCursor<'a> {
    const fn new(ranges: &'a [BookHeading]) -> Self {
        Self { ranges, index: 0 }
    }

    fn level_for(&mut self, row: RenderRow<'_>) -> Option<u8> {
        let row_start = row.spans.first()?.source().start();
        let row_end = row.spans.last()?.source().end();
        while self
            .ranges
            .get(self.index)
            .is_some_and(|range| range.end() <= row_start)
        {
            self.index += 1;
        }
        let range = self.ranges.get(self.index)?;
        (range.start() < row_end && row_start < range.end()).then_some(range.level())
    }
}

fn write_render_row(
    buffer: &mut Buffer,
    area: Rect,
    y: u16,
    row: RenderRow<'_>,
    heading_level: Option<u8>,
    highlights: &mut MatchCursor<'_>,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let x = if matches!(heading_level, Some(1) | Some(2)) {
        let row_width = row.spans.iter().fold(0_u32, |width, span| {
            width.saturating_add(span.cell_width.get())
        });
        let row_width = u16::try_from(row_width).unwrap_or(u16::MAX);
        area.x + area.width.saturating_sub(row_width) / 2
    } else {
        area.x
    };
    let mut cursor = RowCursor {
        x,
        y,
        right: area.right(),
    };
    let mut pending: Option<(RenderSpan, Highlight)> = None;
    for span in row.spans {
        let highlight = highlights.role_for(span.source());
        if let Some((current, current_highlight)) = pending.as_mut()
            && *current_highlight == highlight
            && current.merge(span)
        {
            continue;
        }
        if let Some((current, current_highlight)) = pending.take()
            && !write_render_run(
                buffer,
                &mut cursor,
                row,
                &current,
                current_highlight,
                heading_level,
                symbols,
            )?
        {
            return Ok(());
        }
        pending = Some((span.clone(), highlight));
    }
    if let Some((span, highlight)) = pending {
        write_render_run(
            buffer,
            &mut cursor,
            row,
            &span,
            highlight,
            heading_level,
            symbols,
        )?;
    }
    Ok(())
}

struct RowCursor {
    x: u16,
    y: u16,
    right: u16,
}

fn write_render_run(
    buffer: &mut Buffer,
    cursor: &mut RowCursor,
    row: RenderRow<'_>,
    span: &RenderSpan,
    highlight: Highlight,
    heading_level: Option<u8>,
    symbols: &mut FrameSymbolMeter,
) -> Result<bool, TutError> {
    let width =
        u16::try_from(span.cell_width.get()).expect("projected width fits the terminal width");
    if width > cursor.right.saturating_sub(cursor.x) {
        return Ok(false);
    }
    cursor.x += write_render_span(
        buffer,
        cursor.x,
        cursor.y,
        row.span_text(span),
        span,
        style_for(highlight, heading_level),
        symbols,
    )?;
    Ok(true)
}

fn write_render_span(
    buffer: &mut Buffer,
    x: u16,
    y: u16,
    text: &str,
    span: &RenderSpan,
    style: Style,
    symbols: &mut FrameSymbolMeter,
) -> Result<u16, TutError> {
    let width =
        u16::try_from(span.cell_width.get()).expect("projected width fits the terminal width");
    let one = NonZeroU16::new(1).expect("one is nonzero");

    if span.projection == RenderProjectionKind::Spaces {
        for offset in 0..width {
            let cell = buffer
                .cell_mut((x + offset, y))
                .expect("span was clipped to the buffer area");
            cell.reset();
            symbols.charge(" ")?;
            cell.set_symbol(" ")
                .set_style(style)
                .set_diff_option(CellDiffOption::ForcedWidth(one));
        }
        return Ok(width);
    }

    let forced_width = NonZeroU16::new(width).expect("projected atoms have nonzero width");
    let cell = buffer
        .cell_mut((x, y))
        .expect("span was clipped to the buffer area");
    cell.reset();
    symbols.charge(text)?;
    cell.set_symbol(text)
        .set_style(style)
        .set_diff_option(CellDiffOption::ForcedWidth(forced_width));
    for offset in 1..width {
        let cell = buffer
            .cell_mut((x + offset, y))
            .expect("span was clipped to the buffer area");
        cell.reset();
        cell.set_diff_option(CellDiffOption::Skip);
    }
    Ok(width)
}

fn style_for(highlight: Highlight, heading_level: Option<u8>) -> Style {
    let style = match highlight {
        Highlight::None => Style::default(),
        Highlight::Match => Style::default().add_modifier(Modifier::REVERSED),
        Highlight::Current => Style::default()
            .add_modifier(Modifier::REVERSED | Modifier::BOLD | Modifier::UNDERLINED),
    };
    match heading_level {
        Some(1) if highlight == Highlight::None => {
            style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        }
        Some(2..=6) => style.add_modifier(Modifier::BOLD),
        _ => style,
    }
}

fn render_projected_line(
    buffer: &mut Buffer,
    area: Rect,
    text: &str,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    render_styled_line(buffer, area, text, Style::default(), symbols)
}

fn render_styled_line(
    buffer: &mut Buffer,
    area: Rect,
    text: &str,
    style: Style,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    let Some(content_width) = ContentWidth::new(area.width) else {
        return Ok(());
    };
    if area.height == 0 {
        return Ok(());
    }

    let mut column = DisplayColumn::ZERO;
    let mut x = area.x;
    let mut row = String::new();
    for atom in DisplayAtoms::new(text) {
        let Some(projected) = atom.project(column, content_width) else {
            continue;
        };
        let span = RenderSpan::from_projected(projected, &mut row)?;
        let width =
            u16::try_from(span.cell_width.get()).expect("projected width fits the terminal width");
        if width > area.right().saturating_sub(x) {
            break;
        }
        x += write_render_span(
            buffer,
            x,
            area.y,
            span.standalone_text(&row),
            &span,
            style,
            symbols,
        )?;
        column = DisplayColumn::new(column.get() + u32::from(width));
    }
    Ok(())
}

fn render_centered_line(
    buffer: &mut Buffer,
    area: Rect,
    text: &str,
    symbols: &mut FrameSymbolMeter,
) -> Result<(), TutError> {
    if area.width == 0 || area.height == 0 {
        return Ok(());
    }
    let shown = ellipsize_end(text, area.width)?;
    let used = display_width(&shown);
    let x = area.x + area.width.saturating_sub(used) / 2;
    let y = area.y + area.height.saturating_sub(1) / 2;
    render_projected_line(
        buffer,
        Rect::new(x, y, area.right().saturating_sub(x), 1),
        &shown,
        symbols,
    )
}

fn header_text(filename: &str, path: &str, width: u16) -> Result<String, TutError> {
    let filename = sanitize_text(filename);
    let path = sanitize_text(path);
    if filename == path {
        return ellipsize_end(&filename, width);
    }
    let shown_name = ellipsize_end(&filename, (width / 3).max(1))?;
    let used = display_width(&shown_name);
    if used >= width {
        return Ok(shown_name);
    }

    let separator = if width - used >= 2 { "  " } else { " " };
    let remaining = width.saturating_sub(used + display_width(separator));
    let shown_path = ellipsize_start(&path, remaining)?;
    let mut output = String::new();
    output
        .try_reserve_exact(shown_name.len() + separator.len() + shown_path.len())
        .map_err(|_| TutError::Allocation("header text"))?;
    output.push_str(&shown_name);
    output.push_str(separator);
    output.push_str(&shown_path);
    Ok(output)
}

fn view_header_text(
    filename: &str,
    path: &str,
    book: Option<BookState<'_>>,
    width: u16,
) -> Result<String, TutError> {
    match book {
        Some(book) => book_header_text(book, filename, width),
        None => header_text(filename, path, width),
    }
}

fn book_header_text(
    book: BookState<'_>,
    fallback_name: &str,
    width: u16,
) -> Result<String, TutError> {
    let title = book
        .title
        .map(sanitize_text)
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| sanitize_text(fallback_name));
    let Some(creator) = book
        .creator
        .map(sanitize_text)
        .filter(|creator| !creator.is_empty())
    else {
        return ellipsize_end(&title, width);
    };
    const SEPARATOR: &str = " — ";
    let separator_width = display_width(SEPARATOR);
    if display_width(&title)
        .saturating_add(separator_width)
        .saturating_add(display_width(&creator))
        <= width
    {
        let mut output = String::new();
        output
            .try_reserve_exact(title.len() + SEPARATOR.len() + creator.len())
            .map_err(|_| TutError::Allocation("book header text"))?;
        output.push_str(&title);
        output.push_str(SEPARATOR);
        output.push_str(&creator);
        return Ok(output);
    }
    if width <= separator_width.saturating_add(2) {
        return ellipsize_end(&title, width);
    }

    let title_budget = (width.saturating_mul(2) / 3)
        .max(1)
        .min(width - separator_width - 1);
    let shown_title = ellipsize_end(&title, title_budget)?;
    let creator_budget = width
        .saturating_sub(display_width(&shown_title))
        .saturating_sub(separator_width);
    let shown_creator = ellipsize_end(&creator, creator_budget)?;
    let mut output = String::new();
    output
        .try_reserve_exact(shown_title.len() + SEPARATOR.len() + shown_creator.len())
        .map_err(|_| TutError::Allocation("book header text"))?;
    output.push_str(&shown_title);
    output.push_str(SEPARATOR);
    output.push_str(&shown_creator);
    Ok(output)
}

fn status_text(state: &RenderState<'_>, width: u16) -> Result<String, TutError> {
    if let Some(ViewActivity::Mark(status)) = state.activity {
        let mut message = String::new();
        message
            .try_reserve_exact(16)
            .map_err(|_| TutError::Allocation("mark status"))?;
        match status {
            MarkStatus::Prompt(MarkCommand::Save) => message.push_str("Set mark [a-z]"),
            MarkStatus::Prompt(MarkCommand::Jump) => message.push_str("Go to mark [a-z]"),
            MarkStatus::Saved(letter) => {
                message.push_str("Saved mark ");
                message.push(letter);
            }
            MarkStatus::Missing(letter) => {
                message.push_str("No mark ");
                message.push(letter);
            }
            MarkStatus::NotReady => message.push_str("Page not ready"),
        }
        return Ok(message);
    }
    if let Some(repeat) = state.repeat {
        return repeat_status_text(repeat);
    }
    if let Some(book) = state.book {
        return book_status_text(state, book, width);
    }
    let mut prefix = String::new();
    prefix
        .try_reserve_exact(50)
        .map_err(|_| TutError::Allocation("status text"))?;
    match state.boundary {
        Some(ViewportBoundary::Top) => prefix.push_str("TOP"),
        Some(ViewportBoundary::End) => prefix.push_str("END"),
        Some(ViewportBoundary::All) => prefix.push_str("ALL"),
        None => write!(prefix, "{}%", state.progress.min(100))
            .expect("reserved String formatting is infallible"),
    }
    match (state.current_line, state.total_lines) {
        (Some(current), Some(total)) => write!(prefix, "  {current}/{total}"),
        (Some(current), None) => write!(prefix, "  {current}/?"),
        (None, Some(total)) => write!(prefix, "  ?/{total}"),
        (None, None) => write!(prefix, "  ?/?"),
    }
    .expect("reserved String formatting is infallible");
    compose_status(prefix, state.status, state.activity, width)
}

fn book_status_text(
    state: &RenderState<'_>,
    book: BookState<'_>,
    width: u16,
) -> Result<String, TutError> {
    let mut prefix = String::new();
    prefix
        .try_reserve_exact(64)
        .map_err(|_| TutError::Allocation("book status text"))?;
    write!(prefix, "{}%", state.progress.min(100))
        .expect("reserved String formatting is infallible");
    let progress_len = prefix.len();
    if book.section_total != 0 {
        match book.section_ordinal {
            Some(ordinal) => write!(prefix, "  section {ordinal}/{}", book.section_total),
            None => write!(prefix, "  front matter"),
        }
        .expect("reserved String formatting is infallible");
    }

    let search_reserve = match state.status {
        SearchStatus::Draft { .. } => {
            let mut line = compose_status(String::new(), state.status, None, width)?;
            let remaining = usize::from(width.saturating_sub(display_width(&line)));
            if remaining >= prefix.len() + 2 {
                line.try_reserve_exact(remaining)
                    .map_err(|_| TutError::Allocation("book search position"))?;
                write!(line, "{prefix:>remaining$}")
                    .expect("reserved String formatting is infallible");
            }
            return Ok(line);
        }
        SearchStatus::Committed { .. } => {
            // Allow two spaces, the slash, an ellipsis, and one double-width glyph.
            let reserve = (width / 3).max(6);
            if prefix.len() + usize::from(reserve) > usize::from(width) {
                prefix.truncate(progress_len);
                return compose_status(prefix, state.status, state.activity, width);
            }
            reserve
        }
        SearchStatus::None => 0,
    };
    if book.section_total != 0
        && let Some(title) = book.section_title
    {
        let title = sanitize_text(title);
        let title_budget = width
            .saturating_sub(display_width(&prefix))
            .saturating_sub(2)
            .saturating_sub(search_reserve);
        if title_budget != 0 && !title.is_empty() {
            let shown = ellipsize_end(&title, title_budget)?;
            prefix.push_str("  ");
            prefix.push_str(&shown);
        }
    }
    compose_status(prefix, state.status, state.activity, width)
}

fn pending_status_text(
    status: SearchStatus<'_>,
    repeat: Option<RepeatStatus>,
    width: u16,
) -> Result<String, TutError> {
    if let Some(repeat) = repeat {
        return repeat_status_text(repeat);
    }
    compose_status(String::new(), status, None, width)
}

fn repeat_status_text(repeat: RepeatStatus) -> Result<String, TutError> {
    let mut output = String::new();
    output
        .try_reserve_exact(16)
        .map_err(|_| TutError::Allocation("repeat status text"))?;
    write!(output, "count {}", repeat.value()).expect("reserved String formatting is infallible");
    if repeat.limit_hit() {
        output.push_str(" limit");
    }
    debug_assert!(display_width(&output) <= MIN_TERMINAL_COLUMNS);
    Ok(output)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StatusNotice {
    Searching,
    NoMatches,
    QueryLimit,
    PreparingView,
    GoingToEnd,
}

impl StatusNotice {
    const fn text(self) -> &'static str {
        match self {
            Self::Searching => "searching",
            Self::NoMatches => "no matches",
            Self::QueryLimit => "query limit: 4096 bytes",
            Self::PreparingView => "preparing view",
            Self::GoingToEnd => "going to end",
        }
    }

    const fn compact_text(self) -> &'static str {
        match self {
            Self::QueryLimit => "query limit",
            _ => self.text(),
        }
    }

    const fn suffix(self) -> &'static str {
        match self {
            Self::Searching => " — searching",
            Self::NoMatches => " — no matches",
            Self::QueryLimit => " — query limit: 4096 bytes",
            Self::PreparingView => " — preparing view",
            Self::GoingToEnd => " — going to end",
        }
    }
}

fn compose_status(
    mut prefix: String,
    status: SearchStatus<'_>,
    activity: Option<ViewActivity>,
    width: u16,
) -> Result<String, TutError> {
    let (query, search_notice, preserve_query_tail) = match status {
        SearchStatus::None => (None, None, false),
        SearchStatus::Committed {
            query,
            searching: true,
            ..
        } => (
            Some(sanitize_text(query)),
            Some(StatusNotice::Searching),
            false,
        ),
        SearchStatus::Committed {
            query,
            no_matches: true,
            searching: false,
        } => (
            Some(sanitize_text(query)),
            Some(StatusNotice::NoMatches),
            false,
        ),
        SearchStatus::Committed {
            query,
            no_matches: false,
            searching: false,
        } => (Some(sanitize_text(query)), None, false),
        SearchStatus::Draft {
            draft,
            limit_hit: false,
        } => (Some(sanitize_text(draft)), None, true),
        SearchStatus::Draft {
            draft,
            limit_hit: true,
        } => (
            Some(sanitize_text(draft)),
            Some(StatusNotice::QueryLimit),
            true,
        ),
    };
    let notice = search_notice.or_else(|| {
        activity.and_then(|activity| match activity {
            ViewActivity::PreparingView => Some(StatusNotice::PreparingView),
            ViewActivity::GoingToEnd => Some(StatusNotice::GoingToEnd),
            ViewActivity::Mark(_) => None,
        })
    });

    if query.is_some() {
        prefix.push_str(if prefix.is_empty() { "/" } else { "  /" });
    }
    let suffix = notice.map_or("", StatusNotice::suffix);
    let fixed_width = display_width(&prefix).saturating_add(display_width(suffix));
    if fixed_width > width {
        if let Some(notice) = notice {
            let notice = if display_width(notice.text()) <= width {
                notice.text()
            } else {
                notice.compact_text()
            };
            return ellipsize_end(notice, width);
        }
        return ellipsize_end(&prefix, width);
    }
    let query_budget = width.saturating_sub(fixed_width);
    let shown_query = match query.as_deref() {
        Some(query) if preserve_query_tail => ellipsize_start(query, query_budget)?,
        Some(query) => ellipsize_end(query, query_budget)?,
        None => String::new(),
    };

    let mut output = String::new();
    output
        .try_reserve_exact(prefix.len() + shown_query.len() + suffix.len())
        .map_err(|_| TutError::Allocation("status text"))?;
    output.push_str(&prefix);
    output.push_str(&shown_query);
    output.push_str(suffix);
    Ok(output)
}

fn ellipsize_end(text: &str, maximum: u16) -> Result<String, TutError> {
    if display_width(text) <= maximum {
        return fallible_copy(text, "ellipsized text");
    }
    if maximum == 0 {
        return Ok(String::new());
    }
    if maximum == 1 {
        return fallible_copy("…", "ellipsized text");
    }

    let mut end = 0;
    let maximum = u32::from(maximum);
    let mut used = 0_u32;
    for (offset, grapheme) in text.grapheme_indices(true) {
        let width = u32::from(display_width(grapheme));
        if used + width + 1 > maximum {
            break;
        }
        end = offset + grapheme.len();
        used += width;
    }
    let mut output = String::new();
    output
        .try_reserve_exact(end + "…".len())
        .map_err(|_| TutError::Allocation("ellipsized text"))?;
    output.push_str(&text[..end]);
    output.push('…');
    Ok(output)
}

fn ellipsize_start(text: &str, maximum: u16) -> Result<String, TutError> {
    if display_width(text) <= maximum {
        return fallible_copy(text, "ellipsized text");
    }
    if maximum == 0 {
        return Ok(String::new());
    }
    if maximum == 1 {
        return fallible_copy("…", "ellipsized text");
    }

    let mut start = text.len();
    let maximum = u32::from(maximum);
    let mut used = 1_u32;
    for (offset, grapheme) in text.grapheme_indices(true).rev() {
        let width = u32::from(display_width(grapheme));
        if used + width > maximum {
            break;
        }
        start = offset;
        used += width;
    }
    let mut output = String::new();
    output
        .try_reserve_exact("…".len() + text.len() - start)
        .map_err(|_| TutError::Allocation("ellipsized text"))?;
    output.push('…');
    output.push_str(&text[start..]);
    Ok(output)
}

fn fallible_copy(text: &str, context: &'static str) -> Result<String, TutError> {
    let mut output = String::new();
    output
        .try_reserve_exact(text.len())
        .map_err(|_| TutError::Allocation(context))?;
    output.push_str(text);
    Ok(output)
}

fn display_width(text: &str) -> u16 {
    let content_width = ContentWidth::new(u16::MAX).expect("u16::MAX is nonzero");
    let mut column = DisplayColumn::ZERO;
    for atom in DisplayAtoms::new(text) {
        let Some(projected) = atom.project(column, content_width) else {
            continue;
        };
        column = DisplayColumn::new(column.get().saturating_add(projected.width().get()));
    }
    u16::try_from(column.get()).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::{
        app::{Action, Geometry, RenderRows, app_from_text},
        document::{BookSection, BookStructure, Document},
        source::SourceOffset,
    };

    fn prepare_frame(app: &mut crate::app::App) {
        for _ in 0..1024 {
            if app.frame_ready() {
                return;
            }
            app.advance_background().unwrap();
        }
        panic!("render work exceeded the test step limit");
    }

    fn draw_into(terminal: &mut Terminal<TestBackend>, app: &mut crate::app::App) {
        prepare_frame(app);
        draw_available_into(terminal, app);
    }

    fn draw_available_into(terminal: &mut Terminal<TestBackend>, app: &mut crate::app::App) {
        let state = app.view_state().unwrap();
        let mut symbols = FrameSymbolMeter::new(u64::MAX);
        terminal
            .draw(|frame| render(frame, &state, &mut symbols).unwrap())
            .unwrap();
    }

    fn draw(app: &mut crate::app::App, width: u16, height: u16) -> Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        draw_into(&mut terminal, app);
        terminal.backend().buffer().clone()
    }

    fn draw_state(state: &ViewState<'_>, width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut symbols = FrameSymbolMeter::new(u64::MAX);
        terminal
            .draw(|frame| render(frame, state, &mut symbols).unwrap())
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn draw_available(app: &mut crate::app::App, width: u16, height: u16) -> Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        draw_available_into(&mut terminal, app);
        terminal.backend().buffer().clone()
    }

    fn body_buffer(app: &mut crate::app::App, width: u16, height: u16) -> Buffer {
        let area = Rect::new(0, 0, width, height);
        let mut buffer = Buffer::empty(area);
        prepare_frame(app);
        let state = app.render_state().unwrap();
        let mut symbols = FrameSymbolMeter::new(u64::MAX);
        render_body(&mut buffer, area, state.rows, &[], &mut symbols).unwrap();
        buffer
    }

    fn row_text(buffer: &Buffer, row: u16) -> String {
        (0..buffer.area.width)
            .map(|column| buffer.cell((column, row)).unwrap().symbol())
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    fn actual_symbol_heap_bytes(buffer: &Buffer) -> u64 {
        buffer
            .content()
            .iter()
            .map(|cell| {
                let length = cell.symbol().len();
                if length <= 24 {
                    0
                } else {
                    u64::try_from(length.max(32)).unwrap()
                }
            })
            .sum()
    }

    fn assert_copy_tiers(tiers: &[CopyTier]) {
        assert!(
            tiers
                .windows(2)
                .all(|pair| pair[0].min_columns > pair[1].min_columns)
        );
        for (index, tier) in tiers.iter().enumerate() {
            assert_eq!(pick_copy(tier.min_columns, tiers), tier.text);
            assert_eq!(
                pick_copy(tier.min_columns.saturating_add(1), tiers),
                tier.text
            );
            let narrower = tier.min_columns.saturating_sub(1);
            let expected = tiers.get(index + 1).map_or("", |next| next.text);
            assert_eq!(pick_copy(narrower, tiers), expected);
            assert!(tier.text.is_ascii());
            assert!(!tier.text.contains('…'));
            assert!(display_width(tier.text) <= tier.min_columns);
        }
    }

    #[test]
    fn responsive_copy_tiers_are_complete_and_fit_their_breakpoints() {
        for tiers in [
            READER_FOOTER,
            COMMITTED_SEARCH_FOOTER,
            BOOK_READER_FOOTER,
            BOOK_COMMITTED_SEARCH_FOOTER,
            SEARCH_INPUT_FOOTER,
            READER_HELP_FOOTER,
            SEARCH_HELP_FOOTER,
            TINY_COPY,
        ] {
            assert_copy_tiers(tiers);
        }

        let committed = SearchStatus::Committed {
            query: "needle",
            no_matches: false,
            searching: false,
        };
        let draft = SearchStatus::Draft {
            draft: "needle",
            limit_hit: false,
        };
        assert_eq!(footer_for(SearchStatus::None, 16), "q quit  F1 help");
        assert_eq!(footer_for(SearchStatus::None, 20), "q quit  F1 help  /");
        assert_eq!(
            footer_for(SearchStatus::None, 40),
            "q quit  F1 help  / search  j/k  Space/b"
        );
        assert_eq!(
            footer_for(SearchStatus::None, 80),
            "q quit  F1 help  / search  j/k lines  Space/b pages  n/N matches  1-9 counts"
        );
        assert_eq!(footer_for(committed, 16), "Esc clear q quit");
        assert_eq!(footer_for(committed, 20), "Esc clear q quit n/N");
        assert_eq!(
            footer_for(committed, 40),
            "Esc clear  n/N matches  q quit  F1 help"
        );
        assert_eq!(
            footer_for(committed, 80),
            "Esc clear search  n/N matches  q quit  F1 help  / new search  1-9 counts"
        );
        assert_eq!(footer_for(draft, 16), "Esc cancel Enter");
        assert_eq!(footer_for(draft, 20), "Esc cancel  Enter F1");
        assert_eq!(
            footer_for(draft, 40),
            "Esc cancel Enter Up recall Ctrl-U clear"
        );
        assert_eq!(
            footer_for(draft, 80),
            "Esc cancel Enter Backspace Up recall Ctrl-U clear F1 help Ctrl-C interrupt"
        );
        assert_eq!(pick_copy(16, READER_HELP_FOOTER), "Esc/q/F1 close");
        assert_eq!(pick_copy(16, SEARCH_HELP_FOOTER), "Esc/F1 close");
        assert_eq!(pick_copy(0, TINY_COPY), "");
        assert_eq!(pick_copy(6, TINY_COPY), "resize");
        assert_eq!(pick_copy(12, TINY_COPY), "resize q");
        assert_eq!(pick_copy(16, TINY_COPY), "resize  q quit");

        assert_eq!(
            view_footer_for(SearchStatus::None, true, 80),
            "q quit  F1 help  / search  t sections  [ ] prev/next  j/k  Space/b pages"
        );
        assert_eq!(
            view_footer_for(committed, true, 40),
            "Esc clear n/N t list [ ] q quit F1"
        );
        assert_eq!(
            view_footer_for(SearchStatus::None, true, 16),
            "q quit F1 t list"
        );
        assert_eq!(
            view_footer_for(draft, true, 40),
            "Esc cancel Enter Up recall Ctrl-U clear"
        );
    }

    #[test]
    fn body_chrome_and_tiny_paths_charge_actual_buffer_symbols() {
        let heap_grapheme = format!("a{}", "\u{0301}".repeat(12));
        assert_eq!(heap_grapheme.len(), 25);

        let mut app = app_from_text(Path::new("/tmp/body.txt"), heap_grapheme.clone());
        app.update(Action::Resize(Geometry::new(16, 4))).unwrap();
        prepare_frame(&mut app);
        let state = app.render_state().unwrap();
        let area = Rect::new(0, 0, 16, 1);
        let mut body = Buffer::empty(area);
        let mut body_symbols = FrameSymbolMeter::new(u64::MAX);
        render_body(&mut body, area, state.rows, &[], &mut body_symbols).unwrap();
        assert_eq!(body.cell((0, 0)).unwrap().symbol(), heap_grapheme);
        assert_eq!(body_symbols.used(), 32);
        assert_eq!(body_symbols.used(), actual_symbol_heap_bytes(&body));

        let mut chrome = Buffer::empty(Rect::new(0, 0, 4, 1));
        let mut chrome_symbols = FrameSymbolMeter::new(u64::MAX);
        render_projected_line(
            &mut chrome,
            Rect::new(0, 0, 4, 1),
            &heap_grapheme,
            &mut chrome_symbols,
        )
        .unwrap();
        assert_eq!(chrome.cell((0, 0)).unwrap().symbol(), heap_grapheme);
        assert_eq!(chrome_symbols.used(), 32);
        assert_eq!(chrome_symbols.used(), actual_symbol_heap_bytes(&chrome));

        let mut tiny_app = app_from_text(Path::new("/tmp/tiny.txt"), "body".to_owned());
        let state = tiny_app.view_state().unwrap();
        let mut terminal = Terminal::new(TestBackend::new(12, 3)).unwrap();
        let mut tiny_symbols = FrameSymbolMeter::new(u64::MAX);
        terminal
            .draw(|frame| render(frame, &state, &mut tiny_symbols).unwrap())
            .unwrap();
        assert_eq!(row_text(terminal.backend().buffer(), 0), "resize q");
        assert_eq!(tiny_symbols.used(), 0);
        assert_eq!(
            tiny_symbols.used(),
            actual_symbol_heap_bytes(terminal.backend().buffer())
        );
    }

    #[test]
    fn fresh_frames_and_smaller_resizes_do_not_accumulate_symbol_charges() {
        let heap_grapheme = format!("a{}", "\u{0301}".repeat(12));
        let mut terminal = Terminal::new(TestBackend::new(4, 1)).unwrap();

        for _ in 0..2 {
            let mut symbols = FrameSymbolMeter::new(32);
            terminal
                .draw(|frame| {
                    let area = frame.area();
                    render_projected_line(frame.buffer_mut(), area, &heap_grapheme, &mut symbols)
                        .unwrap();
                })
                .unwrap();
            assert_eq!(symbols.used(), 32);
            assert_eq!(actual_symbol_heap_bytes(terminal.backend().buffer()), 32);
        }

        terminal.resize(Rect::new(0, 0, 2, 1)).unwrap();
        let mut symbols = FrameSymbolMeter::new(0);
        terminal
            .draw(|frame| {
                let area = frame.area();
                render_projected_line(frame.buffer_mut(), area, "x", &mut symbols).unwrap();
            })
            .unwrap();
        assert_eq!(symbols.used(), 0);
        assert_eq!(actual_symbol_heap_bytes(terminal.backend().buffer()), 0);
        assert!(
            terminal
                .current_buffer_mut()
                .content()
                .iter()
                .all(|cell| cell == &ratatui::buffer::Cell::default())
        );
    }

    #[test]
    fn frame_renders_fixed_regions_and_empty_progress() {
        let mut app = app_from_text(Path::new("/tmp/book.txt"), String::new());
        app.update(Action::Resize(Geometry::new(40, 5))).unwrap();
        let buffer = draw(&mut app, 40, 5);
        assert!(row_text(&buffer, 0).starts_with("book.txt"));
        assert_eq!(row_text(&buffer, 3), "ALL  1/1");
        assert_eq!(
            row_text(&buffer, 4),
            "q quit  F1 help  / search  j/k  Space/b"
        );
    }

    #[test]
    fn book_chrome_and_body_share_the_centered_reading_column() {
        let rows = RenderRows::from_prebuilt_runs("paragraph", 1, 9).unwrap();
        let book = BookState {
            title: Some("The Book"),
            creator: Some("Ada Author"),
            section_title: Some("Second Chapter"),
            section_ordinal: Some(2),
            section_total: 12,
            heading_ranges: &[],
        };
        let state = ViewState::Reader(RenderState {
            filename: "opaque-download-name.epub",
            path: "/tmp/opaque-download-name.epub",
            book: Some(book),
            body_width: 80,
            rows: RenderRowsView::from_rows(&rows),
            progress: 37,
            current_line: Some(91),
            total_lines: Some(2_178),
            status: SearchStatus::None,
            activity: None,
            boundary: Some(ViewportBoundary::Top),
            repeat: None,
        });

        let buffer = draw_state(&state, 100, 4);
        assert_eq!(row_text(&buffer, 0), "          The Book — Ada Author");
        assert_eq!(row_text(&buffer, 1), "          paragraph");
        assert_eq!(
            row_text(&buffer, 2),
            "          37%  section 2/12  Second Chapter"
        );
        assert!(!row_text(&buffer, 0).contains("opaque-download-name"));
        assert!(!row_text(&buffer, 2).contains("91/2178"));
        assert_eq!(
            row_text(&buffer, 3),
            "          q quit  F1 help  / search  t sections  [ ] prev/next  j/k  Space/b pages"
        );
    }

    #[test]
    fn pending_book_footer_uses_the_reading_width_and_search_mode() {
        let mut pending = PendingState {
            filename: "book.epub",
            path: "/tmp/book.epub",
            book: Some(BookState {
                title: Some("Book"),
                creator: None,
                section_title: Some("First"),
                section_ordinal: Some(1),
                section_total: 4,
                heading_ranges: &[],
            }),
            body_width: 36,
            status: SearchStatus::None,
            repeat: None,
        };
        let screen = draw_state(&ViewState::Pending(PendingState { ..pending }), 40, 4);
        assert_eq!(row_text(&screen, 3), "  q quit F1 help / search t sections");
        pending.status = SearchStatus::Draft {
            draft: "t",
            limit_hit: false,
        };
        let screen = draw_state(&ViewState::Pending(pending), 40, 4);
        assert_eq!(row_text(&screen, 2), "  /t");
        assert_eq!(row_text(&screen, 3), "  Esc cancel  Enter F1");
    }

    #[test]
    fn repeat_status_preempts_reader_chrome_and_clears_shorter_updates() {
        let backend = TestBackend::new(16, 4);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = app_from_text(Path::new("/tmp/book.txt"), String::new());
        app.update(Action::Resize(Geometry::new(16, 4))).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 2), "ALL  1/1");

        for digit in [9, 9, 9, 9, 0] {
            app.update(Action::RepeatDigit(digit)).unwrap();
        }
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 2), "count 9999 limit");
        assert_eq!(row_text(terminal.backend().buffer(), 3), "q quit  F1 help");

        app.update(Action::RepeatBackspace).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 2), "count 9999");
        for column in 10..16 {
            assert_eq!(
                terminal
                    .backend()
                    .buffer()
                    .cell((column, 2))
                    .unwrap()
                    .symbol(),
                " "
            );
        }

        app.update(Action::RepeatBackspace).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 2), "count 999");
        app.update(Action::RepeatCancel).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 2), "ALL  1/1");
    }

    #[test]
    fn pending_shell_shows_the_active_repeat_without_document_rows() {
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "x".repeat(4096));
        app.update(Action::Resize(Geometry::new(40, 4))).unwrap();
        app.update(Action::RepeatDigit(1)).unwrap();
        app.update(Action::RepeatDigit(2)).unwrap();
        assert!(!app.frame_ready());

        let buffer = draw_available(&mut app, 40, 4);
        assert_eq!(row_text(&buffer, 1).trim(), "Preparing view…");
        assert_eq!(row_text(&buffer, 2), "count 12");
        assert_eq!(
            row_text(&buffer, 3),
            "q quit  F1 help  / search  j/k  Space/b"
        );
    }

    #[test]
    fn footer_tracks_search_input_context() {
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "body".to_owned());
        app.update(Action::Resize(Geometry::new(48, 4))).unwrap();
        app.update(Action::BeginSearch).unwrap();

        let buffer = draw(&mut app, 48, 4);
        assert_eq!(
            row_text(&buffer, 3),
            "Esc cancel Enter Up recall Ctrl-U clear"
        );

        app.update(Action::ShowHelp).unwrap();
        let buffer = draw(&mut app, 48, 4);
        assert_eq!(row_text(&buffer, 3), "Esc/F1 close help  Ctrl-C interrupt");
    }

    #[test]
    fn recalled_search_status_and_clear_remove_stale_query_cells() {
        let backend = TestBackend::new(40, 4);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "needle".to_owned());
        app.update(Action::Resize(Geometry::new(40, 4))).unwrap();
        app.update(Action::BeginSearch).unwrap();
        for character in "needle".chars() {
            app.update(Action::SearchInsert(character)).unwrap();
        }
        app.update(Action::SearchCommit).unwrap();
        app.update(Action::BeginSearch).unwrap();
        app.update(Action::SearchRecall).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(
            row_text(terminal.backend().buffer(), 2),
            "ALL  1/1  /needle"
        );

        app.update(Action::SearchClearDraft).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 2), "ALL  1/1  /");
        for column in 11..40 {
            assert_eq!(
                terminal
                    .backend()
                    .buffer()
                    .cell((column, 2))
                    .unwrap()
                    .symbol(),
                " "
            );
        }
    }

    #[test]
    fn responsive_footer_clears_hints_across_mode_and_width_changes() {
        let backend = TestBackend::new(80, 4);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "body".to_owned());
        app.update(Action::Resize(Geometry::new(80, 4))).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(
            row_text(terminal.backend().buffer(), 3),
            "q quit  F1 help  / search  j/k lines  Space/b pages  n/N matches  1-9 counts"
        );

        terminal.backend_mut().resize(40, 4);
        app.update(Action::Resize(Geometry::new(40, 4))).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(
            row_text(terminal.backend().buffer(), 3),
            "q quit  F1 help  / search  j/k  Space/b"
        );

        app.update(Action::BeginSearch).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(
            row_text(terminal.backend().buffer(), 3),
            "Esc cancel Enter Up recall Ctrl-U clear"
        );
        for column in 39..40 {
            assert_eq!(
                terminal
                    .backend()
                    .buffer()
                    .cell((column, 3))
                    .unwrap()
                    .symbol(),
                " "
            );
        }

        terminal.backend_mut().resize(16, 4);
        app.update(Action::Resize(Geometry::new(16, 4))).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 3), "Esc cancel Enter");
    }

    #[test]
    fn pending_shell_is_immediate_static_and_responsive() {
        let mut normal = app_from_text(Path::new("/tmp/資料e\u{301}/book.txt"), "x".repeat(4096));
        normal
            .update(Action::Resize(Geometry::new(80, 24)))
            .unwrap();
        assert!(!normal.frame_ready());
        let normal = draw_available(&mut normal, 80, 24);
        assert!(row_text(&normal, 0).starts_with("book.txt"));
        assert_eq!(row_text(&normal, 11).trim(), "Preparing view…");
        assert_eq!(row_text(&normal, 22), "");
        assert_eq!(
            row_text(&normal, 23),
            "q quit  F1 help  / search  j/k lines  Space/b pages  n/N matches  1-9 counts"
        );

        let mut minimum = app_from_text(Path::new("/tmp/book.txt"), "x".repeat(4096));
        minimum
            .update(Action::Resize(Geometry::new(16, 4)))
            .unwrap();
        assert!(!minimum.frame_ready());
        let minimum = draw_available(&mut minimum, 16, 4);
        assert_eq!(row_text(&minimum, 1), "Preparing view…");
        assert_eq!(row_text(&minimum, 2), "");
        assert_eq!(row_text(&minimum, 3), "q quit  F1 help");
    }

    #[test]
    fn pending_shell_preserves_unicode_search_input_without_document_rows() {
        let mut app = app_from_text(Path::new("/tmp/資料e\u{301}.txt"), "x".repeat(4096));
        app.update(Action::Resize(Geometry::new(40, 4))).unwrap();
        app.update(Action::BeginSearch).unwrap();
        for character in "prefixe\u{301}終".chars() {
            app.update(Action::SearchInsert(character)).unwrap();
        }

        let buffer = draw_available(&mut app, 40, 4);
        assert_eq!(buffer.cell((0, 0)).unwrap().symbol(), "資");
        assert_eq!(buffer.cell((2, 0)).unwrap().symbol(), "料");
        assert_eq!(buffer.cell((4, 0)).unwrap().symbol(), "é");
        assert_eq!(row_text(&buffer, 1).trim(), "Preparing view…");
        assert_eq!(row_text(&buffer, 2), "/prefixé終");
        assert_eq!(
            row_text(&buffer, 3),
            "Esc cancel Enter Up recall Ctrl-U clear"
        );
    }

    #[test]
    fn help_renders_full_and_compact_keyboard_guides() {
        let mut full = app_from_text(Path::new("/tmp/book.txt"), "body".to_owned());
        full.update(Action::Resize(Geometry::new(80, 24))).unwrap();
        full.update(Action::ShowHelp).unwrap();
        let full = draw(&mut full, 80, 24);
        assert_eq!(row_text(&full, 0), "TUT keyboard help");
        assert_eq!(row_text(&full, 1), "Navigation");
        assert_eq!(row_text(&full, 11), "Search");
        assert_eq!(
            row_text(&full, 13),
            "  Up                   recall current query"
        );
        assert_eq!(
            row_text(&full, 14),
            "  Ctrl-U               clear search draft"
        );
        assert_eq!(row_text(&full, 18), "General");
        assert_eq!(row_text(&full, 23), "Esc/q/F1 close help  Ctrl-C interrupt");

        let mut compact = app_from_text(Path::new("/tmp/book.txt"), "body".to_owned());
        compact
            .update(Action::Resize(Geometry::new(16, 4)))
            .unwrap();
        compact.update(Action::ShowHelp).unwrap();
        let compact = draw(&mut compact, 16, 4);
        assert!(row_text(&compact, 0).starts_with("TUT keyboard"));
        assert!(row_text(&compact, 1).starts_with("1-9 + j/k"));
        assert!(row_text(&compact, 2).starts_with("/ search"));
        assert_eq!(row_text(&compact, 3), "Esc/q/F1 close");
    }

    #[test]
    fn mark_prompts_fit_the_smallest_reader_and_cancel_cleanly() {
        let mut app = app_from_text(Path::new("notes.txt"), "body".to_owned());
        app.update(Action::Resize(Geometry::new(16, 4))).unwrap();
        let original = draw(&mut app, 16, 4);
        app.update(Action::RepeatDigit(3)).unwrap();
        app.update(Action::BeginMark(MarkCommand::Jump)).unwrap();
        let prompt = draw(&mut app, 16, 4);
        assert_eq!(row_text(&prompt, 2), "Go to mark [a-z]");
        assert_eq!(prompt.cell((0, 2)).unwrap().modifier, Modifier::BOLD);
        assert_eq!(row_text(&prompt, 3), "Esc cancel");
        app.update(Action::CancelMark).unwrap();
        assert_eq!(draw(&mut app, 16, 4), original);
        app.update(Action::BeginMark(MarkCommand::Jump)).unwrap();
        app.update(Action::MarkLetter('x')).unwrap();
        assert_eq!(row_text(&draw(&mut app, 16, 4), 2), "No mark x");
        app.update(Action::SearchCancel).unwrap();
        assert_eq!(draw(&mut app, 16, 4), original);
    }

    #[test]
    fn book_help_adds_section_navigation_without_changing_plain_help() {
        let full = draw_state(
            &ViewState::Help {
                q_closes: true,
                book: true,
            },
            80,
            24,
        );
        assert_eq!(
            row_text(&full, 11),
            "  [/]                  previous / next section"
        );
        assert_eq!(row_text(&full, 12), "Search");

        let compact = draw_state(
            &ViewState::Help {
                q_closes: true,
                book: true,
            },
            16,
            4,
        );
        assert!(row_text(&compact, 1).starts_with("[/] sections"));
        assert!(row_text(&compact, 2).starts_with("1-9 + j/k"));
    }

    #[test]
    fn complete_help_lines_fit_each_width_tier() {
        assert!(NARROW_HELP.iter().all(|line| display_width(line) <= 16));
        assert!(SHORT_HELP.iter().all(|line| display_width(line) <= 24));
        assert!(COMPACT_HELP.iter().all(|line| display_width(line) <= 44));
        assert!(FULL_HELP.iter().all(|line| display_width(line) <= 46));
        assert!(display_width(BOOK_COMPACT_HELP) <= 44);
        assert!(display_width(BOOK_FULL_HELP) <= 46);
    }

    #[test]
    fn help_uses_complete_short_commands_even_in_tall_narrow_windows() {
        let help = ViewState::Help {
            q_closes: false,
            book: true,
        };
        let narrow = draw_state(&help, 16, 24);
        assert_eq!(row_text(&narrow, 1), "[/] sections");
        assert_eq!(row_text(&narrow, 2), "1-9 + j/k repeat");
        assert_eq!(row_text(&narrow, 3), "/ search");
        assert_eq!(row_text(&narrow, 23), "Esc/F1 close");

        let medium = draw_state(&help, 24, 10);
        assert_eq!(row_text(&medium, 1), "[ ]  prev/next section");
        assert_eq!(row_text(&medium, 4), "n/N  next/prev match");
        let short = draw_state(&help, 40, 12);
        assert_eq!(row_text(&short, 9), "Esc  clear search");
        assert_eq!(row_text(&draw_state(&help, 46, 24), 1), "Navigation");
    }

    #[test]
    fn section_selection_reverses_only_the_title_and_keeps_the_pointer() {
        let sections = [
            BookSection::new("First".to_owned(), 1, SourceOffset::ZERO).unwrap(),
            BookSection::new("第二章".to_owned(), 2, SourceOffset::new(10)).unwrap(),
        ];
        let state = ViewState::Sections {
            sections: &sections,
            selected: 1,
        };
        let screen = draw_state(&state, 16, 4);
        assert_eq!(screen.cell((0, 2)).unwrap().symbol(), ">");
        assert_eq!(screen.cell((2, 1)).unwrap().modifier, Modifier::empty());
        assert_eq!(screen.cell((3, 2)).unwrap().modifier, Modifier::empty());
        assert_eq!(screen.cell((4, 2)).unwrap().modifier, Modifier::REVERSED);
        assert_eq!(screen.cell((8, 2)).unwrap().modifier, Modifier::REVERSED);
        assert_eq!(screen.cell((10, 2)).unwrap().modifier, Modifier::empty());
    }

    #[test]
    fn sections_keep_the_selection_visible_across_resize() {
        assert_copy_tiers(SECTIONS_FOOTER);
        let sections = [
            BookSection::new("First".to_owned(), 1, SourceOffset::ZERO).unwrap(),
            BookSection::new("Part".to_owned(), 1, SourceOffset::new(10)).unwrap(),
            BookSection::new("Last".to_owned(), 2, SourceOffset::new(20)).unwrap(),
        ];
        let state = ViewState::Sections {
            sections: &sections,
            selected: 2,
        };
        let narrow = draw_state(&state, 16, 4);
        assert_eq!(row_text(&narrow, 0), "Sections  3/3");
        assert_eq!(row_text(&narrow, 1), "  Part");
        assert_eq!(row_text(&narrow, 2), ">   Last");
        assert_eq!(row_text(&narrow, 3), "j/k  Enter  Esc");

        let wide = draw_state(&state, 80, 24);
        assert_eq!(row_text(&wide, 1), "  First");
        assert_eq!(row_text(&wide, 3), ">   Last");
        assert!(row_text(&wide, 23).contains("Enter jump"));
    }

    #[test]
    fn section_titles_escape_controls_and_clip_at_grapheme_boundaries() {
        let sections = [
            BookSection::new("A\x1bB".to_owned(), 1, SourceOffset::ZERO).unwrap(),
            BookSection::new("第一章第二章第三章".to_owned(), 1, SourceOffset::new(1)).unwrap(),
        ];
        let state = ViewState::Sections {
            sections: &sections,
            selected: 0,
        };
        let screen = draw_state(&state, 16, 4);
        assert_eq!(row_text(&screen, 1), "> A\\x1bB");
        assert_eq!(screen.cell((12, 2)).unwrap().symbol(), "章");
        assert_eq!(screen.cell((14, 2)).unwrap().symbol(), "…");
    }

    #[test]
    fn book_help_exposes_the_section_list_key_at_minimum_width() {
        let help = ViewState::Help {
            q_closes: true,
            book: true,
        };
        assert!(row_text(&draw_state(&help, 16, 4), 0).contains("t sections"));
        assert!(row_text(&draw_state(&help, 80, 24), 0).contains("t sections"));
    }

    #[test]
    fn dismissing_help_restores_reader_content_and_clears_overlay_rows() {
        let backend = TestBackend::new(40, 8);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "reader body".to_owned());
        app.update(Action::Resize(Geometry::new(40, 8))).unwrap();
        draw_into(&mut terminal, &mut app);

        app.update(Action::ShowHelp).unwrap();
        draw_into(&mut terminal, &mut app);
        assert!(row_text(terminal.backend().buffer(), 2).starts_with("/ search"));

        app.update(Action::DismissHelp).unwrap();
        draw_into(&mut terminal, &mut app);
        assert_eq!(
            terminal.backend().buffer().cell((0, 1)).unwrap().symbol(),
            "reader body"
        );
        assert_eq!(row_text(terminal.backend().buffer(), 2), "");
        assert_eq!(
            row_text(terminal.backend().buffer(), 7),
            "q quit  F1 help  / search  j/k  Space/b"
        );
    }

    #[test]
    fn body_uses_highlight_and_forced_width_metadata() {
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "ｶﾞ cat".to_owned());
        app.update(Action::Resize(Geometry::new(20, 4))).unwrap();
        prepare_frame(&mut app);
        app.update(Action::BeginSearch).unwrap();
        for character in "cat".chars() {
            app.update(Action::SearchInsert(character)).unwrap();
        }
        app.update(Action::SearchCommit).unwrap();
        app.advance_background().unwrap();
        let buffer = draw(&mut app, 20, 4);
        let first = buffer.cell((0, 1)).unwrap();
        assert_eq!(first.symbol(), "ｶﾞ ");
        assert_eq!(
            first.diff_option,
            CellDiffOption::ForcedWidth(NonZeroU16::new(2).unwrap())
        );
        let current = buffer.cell((2, 1)).unwrap();
        assert!(current.modifier.contains(Modifier::REVERSED));
        assert!(current.modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn next_match_moves_the_underline_between_hits_in_one_heading() {
        fn settled_frame(app: &mut crate::app::App) -> Buffer {
            for _ in 0..32 {
                let _ = app.view_state().unwrap();
                if !app.has_background_work() {
                    return draw(app, 16, 4);
                }
                app.advance_background().unwrap();
            }
            panic!("heading highlights did not settle");
        }

        let text = "船与船";
        let heading =
            BookHeading::new(1, SourceOffset::ZERO, SourceOffset::from_usize(text.len())).unwrap();
        let book = BookStructure::new(None, None, vec![], vec![heading]);
        let document = Document::from_book_text(Path::new("test.epub"), text.to_owned(), book);
        let mut app = crate::app::App::new(document);
        app.update(Action::Resize(Geometry::new(16, 4))).unwrap();
        prepare_frame(&mut app);
        app.update(Action::BeginSearch).unwrap();
        app.update(Action::SearchInsert('船')).unwrap();
        app.update(Action::SearchCommit).unwrap();
        let first = settled_frame(&mut app);
        let selected = Modifier::BOLD | Modifier::UNDERLINED | Modifier::REVERSED;
        assert_eq!(first.cell((5, 1)).unwrap().modifier, selected);
        assert_eq!(first.cell((9, 1)).unwrap().modifier, Modifier::REVERSED);

        app.update(Action::NextMatch).unwrap();
        let next = settled_frame(&mut app);
        assert_eq!(next.cell((5, 1)).unwrap().modifier, Modifier::REVERSED);
        assert_eq!(next.cell((9, 1)).unwrap().modifier, selected);
        assert_eq!(
            next.cell((7, 1)).unwrap().modifier,
            Modifier::BOLD | Modifier::UNDERLINED
        );
    }

    #[test]
    fn toc_targets_and_heading_ranges_remain_independent_during_styled_rendering() {
        let section_target = SourceOffset::from_usize(10);
        let headings = vec![
            BookHeading::new(1, SourceOffset::from_usize(0), SourceOffset::from_usize(4)).unwrap(),
            BookHeading::new(2, SourceOffset::from_usize(5), SourceOffset::from_usize(9)).unwrap(),
            BookHeading::new(
                3,
                SourceOffset::from_usize(16),
                SourceOffset::from_usize(20),
            )
            .unwrap(),
        ];
        let book = BookStructure::new(
            Some("The Book".to_owned()),
            None,
            vec![BookSection::new("Chapter".to_owned(), 1, section_target).unwrap()],
            headings,
        );
        let document = Document::from_book_text(
            Path::new("/tmp/book.epub"),
            "head\nhead\nplain\nbody".to_owned(),
            book,
        );
        let mut app = crate::app::App::new(document);
        app.update(Action::Resize(Geometry::new(20, 7))).unwrap();
        prepare_frame(&mut app);
        app.update(Action::BeginSearch).unwrap();
        for character in "head".chars() {
            app.update(Action::SearchInsert(character)).unwrap();
        }
        app.update(Action::SearchCommit).unwrap();
        for _ in 0..2 {
            let _ = app.render_state().unwrap();
            for _ in 0..32 {
                if !app.has_background_work() {
                    break;
                }
                app.advance_background().unwrap();
            }
            assert!(!app.has_background_work());
        }

        let state = app.render_state().unwrap();
        let book = state.book.expect("book metadata remains attached");
        assert_eq!(book.section_ordinal, None);
        assert_eq!(book.heading_ranges[0].start(), SourceOffset::from_usize(0));
        let area = Rect::new(0, 0, 20, 4);
        let mut buffer = Buffer::empty(area);
        let mut symbols = FrameSymbolMeter::new(u64::MAX);
        render_body(
            &mut buffer,
            area,
            state.rows,
            book.heading_ranges,
            &mut symbols,
        )
        .unwrap();

        let primary = buffer.cell((8, 0)).unwrap();
        assert_eq!(primary.symbol(), "head");
        assert!(primary.modifier.contains(Modifier::REVERSED));
        assert!(primary.modifier.contains(Modifier::BOLD));
        assert!(primary.modifier.contains(Modifier::UNDERLINED));

        let secondary = buffer.cell((8, 1)).unwrap();
        assert_eq!(secondary.symbol(), "head");
        assert!(secondary.modifier.contains(Modifier::REVERSED));
        assert!(secondary.modifier.contains(Modifier::BOLD));
        assert!(!secondary.modifier.contains(Modifier::UNDERLINED));

        let toc_target = buffer.cell((0, 2)).unwrap();
        assert_eq!(toc_target.symbol(), "plain");
        assert_eq!(toc_target.modifier, Modifier::empty());

        let tertiary = buffer.cell((0, 3)).unwrap();
        assert_eq!(tertiary.symbol(), "body");
        assert!(tertiary.modifier.contains(Modifier::BOLD));
        assert!(!tertiary.modifier.contains(Modifier::UNDERLINED));
        for level in 3..=6 {
            let style = style_for(Highlight::None, Some(level));
            assert!(style.add_modifier.contains(Modifier::BOLD));
            assert!(!style.add_modifier.contains(Modifier::UNDERLINED));
        }
    }

    #[test]
    fn compacted_spans_clear_cells_when_the_next_frame_is_shorter() {
        let mut long = app_from_text(Path::new("/tmp/book.txt"), "abcdef".to_owned());
        long.update(Action::Resize(Geometry::new(20, 4))).unwrap();
        let previous = body_buffer(&mut long, 20, 1);

        let mut short = app_from_text(Path::new("/tmp/book.txt"), "a".to_owned());
        short.update(Action::Resize(Geometry::new(20, 4))).unwrap();
        let next = body_buffer(&mut short, 20, 1);
        let body_updates: Vec<_> = previous
            .diff_iter(&next)
            .filter_map(|(x, y, _)| (y == 0).then_some(x))
            .collect();

        assert_eq!(body_updates, (0..6).collect::<Vec<_>>());
    }

    #[test]
    fn consecutive_terminal_frames_clear_shortened_body_cells() {
        let backend = TestBackend::new(20, 4);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "abcdef\nx".to_owned());
        app.update(Action::Resize(Geometry::new(20, 4))).unwrap();

        draw_into(&mut terminal, &mut app);
        assert_eq!(row_text(terminal.backend().buffer(), 1), "abcdef");

        app.update(Action::LineDown).unwrap();
        for _ in 0..16 {
            if !app.has_background_work() {
                break;
            }
            app.advance_background().unwrap();
        }
        assert!(!app.has_background_work());
        draw_into(&mut terminal, &mut app);

        assert_eq!(row_text(terminal.backend().buffer(), 1), "x");
        for column in 1..6 {
            let cell = terminal.backend().buffer().cell((column, 1)).unwrap();
            assert_eq!(cell.symbol(), " ");
            assert_eq!(cell.modifier, Modifier::empty());
            assert_eq!(cell.diff_option, CellDiffOption::None);
        }
    }

    #[test]
    fn long_queries_preserve_fixed_status_indicators() {
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "body".to_owned());
        app.update(Action::Resize(Geometry::new(48, 4))).unwrap();
        app.update(Action::BeginSearch).unwrap();
        for character in "q".repeat(128).chars() {
            app.update(Action::SearchInsert(character)).unwrap();
        }
        app.update(Action::SearchCommit).unwrap();
        assert!(row_text(&draw(&mut app, 48, 4), 2).ends_with("— searching"));
        app.advance_background().unwrap();
        assert!(row_text(&draw(&mut app, 48, 4), 2).ends_with("— no matches"));
    }

    #[test]
    fn book_search_reserves_space_for_the_query_before_position_details() {
        let mut state = RenderState {
            filename: "book.epub",
            path: "/tmp/book.epub",
            book: Some(BookState {
                title: None,
                creator: None,
                section_title: Some("Last chapter"),
                section_ordinal: Some(4096),
                section_total: 4096,
                heading_ranges: &[],
            }),
            body_width: 16,
            rows: RenderRowsView::empty(),
            progress: 100,
            current_line: None,
            total_lines: None,
            status: SearchStatus::Draft {
                draft: "southbound and northbound渡船",
                limit_hit: false,
            },
            activity: None,
            boundary: None,
            repeat: None,
        };

        assert_eq!(status_text(&state, 16).unwrap(), "/…northbound渡船");
        assert_eq!(status_text(&state, 20).unwrap(), "/…and northbound渡船");
        let wide = status_text(&state, 80).unwrap();
        assert!(wide.starts_with("/southbound and northbound渡船"));
        assert!(wide.ends_with("100%  section 4096/4096"));
        assert_eq!(display_width(&wide), 80);
        state.status = SearchStatus::Committed {
            query: "渡船",
            searching: false,
            no_matches: false,
        };
        assert_eq!(status_text(&state, 16).unwrap(), "100%  /渡船");
    }

    #[test]
    fn long_search_drafts_keep_the_latest_text_visible() {
        let state = RenderState {
            filename: "book.txt",
            path: "/tmp/book.txt",
            book: None,
            body_width: 18,
            rows: RenderRowsView::empty(),
            progress: 12,
            current_line: Some(7),
            total_lines: Some(9),
            status: SearchStatus::Draft {
                draft: "abcdefghij",
                limit_hit: false,
            },
            activity: None,
            boundary: None,
            repeat: None,
        };

        assert_eq!(status_text(&state, 18).unwrap(), "12%  7/9  /…efghij");
    }

    #[test]
    fn search_draft_clipping_preserves_unicode_graphemes_and_limit_notice() {
        let state = RenderState {
            filename: "book.txt",
            path: "/tmp/book.txt",
            book: None,
            body_width: 48,
            rows: RenderRowsView::empty(),
            progress: 12,
            current_line: Some(7),
            total_lines: Some(9),
            status: SearchStatus::Draft {
                draft: "prefixe\u{301}終",
                limit_hit: false,
            },
            activity: None,
            boundary: None,
            repeat: None,
        };
        assert_eq!(status_text(&state, 15).unwrap(), "12%  7/9  /…e\u{301}終");

        let state = RenderState {
            status: SearchStatus::Draft {
                draft: "abcdefghijklmnopqrstuvwxyz",
                limit_hit: true,
            },
            ..state
        };
        let status = status_text(&state, 48).unwrap();
        assert!(status.contains("/…qrstuvwxyz"), "{status:?}");
        assert!(status.ends_with(" — query limit: 4096 bytes"));
    }

    #[test]
    fn committed_searches_keep_the_query_prefix_visible() {
        let state = RenderState {
            filename: "book.txt",
            path: "/tmp/book.txt",
            book: None,
            body_width: 18,
            rows: RenderRowsView::empty(),
            progress: 12,
            current_line: Some(7),
            total_lines: Some(9),
            status: SearchStatus::Committed {
                query: "abcdefghij",
                no_matches: false,
                searching: false,
            },
            activity: None,
            boundary: None,
            repeat: None,
        };

        assert_eq!(status_text(&state, 18).unwrap(), "12%  7/9  /abcdef…");
    }

    #[test]
    fn viewport_boundaries_replace_only_the_progress_slot() {
        let mut state = RenderState {
            filename: "book.txt",
            path: "/tmp/book.txt",
            book: None,
            body_width: 40,
            rows: RenderRowsView::empty(),
            progress: 12,
            current_line: Some(7),
            total_lines: Some(9),
            status: SearchStatus::None,
            activity: None,
            boundary: None,
            repeat: None,
        };

        assert_eq!(status_text(&state, 40).unwrap(), "12%  7/9");
        for (boundary, expected) in [
            (ViewportBoundary::Top, "TOP  7/9"),
            (ViewportBoundary::End, "END  7/9"),
            (ViewportBoundary::All, "ALL  7/9"),
        ] {
            state.boundary = Some(boundary);
            assert_eq!(status_text(&state, 40).unwrap(), expected);
        }
    }

    #[test]
    fn status_notices_preempt_generic_activity_and_survive_narrow_frames() {
        let mut state = RenderState {
            filename: "book.txt",
            path: "/tmp/book.txt",
            book: None,
            body_width: 40,
            rows: RenderRowsView::empty(),
            progress: 12,
            current_line: Some(7),
            total_lines: Some(9),
            status: SearchStatus::None,
            activity: Some(ViewActivity::PreparingView),
            boundary: Some(ViewportBoundary::Top),
            repeat: None,
        };

        assert_eq!(
            status_text(&state, 40).unwrap(),
            "TOP  7/9 — preparing view"
        );
        assert_eq!(status_text(&state, 16).unwrap(), "preparing view");

        state.activity = Some(ViewActivity::GoingToEnd);
        assert_eq!(status_text(&state, 16).unwrap(), "going to end");

        state.status = SearchStatus::Committed {
            query: "e\u{301}終needle",
            no_matches: false,
            searching: true,
        };
        state.activity = Some(ViewActivity::PreparingView);
        assert_eq!(status_text(&state, 16).unwrap(), "searching");

        state.status = SearchStatus::Committed {
            query: "needle",
            no_matches: true,
            searching: false,
        };
        assert_eq!(status_text(&state, 16).unwrap(), "no matches");

        let limit_draft = "x".repeat(4096);
        state.status = SearchStatus::Draft {
            draft: &limit_draft,
            limit_hit: true,
        };
        assert_eq!(status_text(&state, 16).unwrap(), "query limit");
    }

    #[test]
    fn incomplete_line_coordinates_are_explicit() {
        let state = RenderState {
            filename: "book.txt",
            path: "/tmp/book.txt",
            book: None,
            body_width: 40,
            rows: RenderRowsView::empty(),
            progress: 12,
            current_line: Some(7),
            total_lines: None,
            status: SearchStatus::None,
            activity: None,
            boundary: None,
            repeat: None,
        };
        assert_eq!(status_text(&state, 40).unwrap(), "12%  7/?");

        let state = RenderState {
            current_line: None,
            ..state
        };
        assert_eq!(status_text(&state, 40).unwrap(), "12%  ?/?");
    }

    #[test]
    fn identical_source_names_are_not_repeated_in_the_header() {
        let state = RenderState {
            filename: "standard input",
            path: "standard input",
            book: None,
            body_width: 40,
            rows: RenderRowsView::empty(),
            progress: 100,
            current_line: Some(1),
            total_lines: Some(1),
            status: SearchStatus::None,
            activity: None,
            boundary: None,
            repeat: None,
        };
        assert_eq!(
            header_text(state.filename, state.path, 40).unwrap(),
            "standard input"
        );
    }

    #[test]
    fn book_header_falls_back_to_the_sanitized_filename_without_a_title() {
        let book = BookState {
            title: None,
            creator: Some("Ada Author"),
            section_title: None,
            section_ordinal: None,
            section_total: 0,
            heading_ranges: &[],
        };
        assert_eq!(
            view_header_text("unsafe\u{001b}.epub", "/tmp/unsafe.epub", Some(book), 40,).unwrap(),
            "unsafe\\x1b.epub — Ada Author"
        );
    }

    #[test]
    fn books_without_sections_show_progress_without_section_commands() {
        let state = RenderState {
            filename: "book.epub",
            path: "/tmp/book.epub",
            book: Some(BookState {
                title: Some("The Book"),
                creator: None,
                section_title: None,
                section_ordinal: None,
                section_total: 0,
                heading_ranges: &[],
            }),
            body_width: 40,
            rows: RenderRowsView::empty(),
            progress: 55,
            current_line: None,
            total_lines: None,
            status: SearchStatus::None,
            activity: None,
            boundary: Some(ViewportBoundary::Top),
            repeat: None,
        };
        assert_eq!(status_text(&state, 40).unwrap(), "55%");
        assert_eq!(
            view_footer_for(SearchStatus::None, false, 40),
            "q quit  F1 help  / search  j/k  Space/b"
        );
    }

    #[test]
    fn book_status_names_content_before_the_first_section_as_front_matter() {
        let state = RenderState {
            filename: "book.epub",
            path: "/tmp/book.epub",
            book: Some(BookState {
                title: Some("The Book"),
                creator: None,
                section_title: None,
                section_ordinal: None,
                section_total: 26,
                heading_ranges: &[],
            }),
            body_width: 40,
            rows: RenderRowsView::empty(),
            progress: 4,
            current_line: None,
            total_lines: None,
            status: SearchStatus::None,
            activity: None,
            boundary: Some(ViewportBoundary::Top),
            repeat: None,
        };
        assert_eq!(status_text(&state, 40).unwrap(), "4%  front matter");
    }

    #[test]
    fn tiny_frames_prioritize_recovery_and_exit_hints() {
        let mut app = app_from_text(Path::new("/tmp/book.txt"), "body".to_owned());
        let buffer = draw(&mut app, 12, 3);
        assert_eq!(row_text(&buffer, 0), "resize q");
        assert_eq!(row_text(&buffer, 1), "");
    }

    #[test]
    fn ellipsis_preserves_grapheme_boundaries() {
        assert_eq!(ellipsize_end("aébc", 3).unwrap(), "aé…");
        assert_eq!(ellipsize_start("aébc", 3).unwrap(), "…bc");

        let long = "a".repeat(usize::from(u16::MAX) + 1);
        assert_eq!(
            display_width(&ellipsize_end(&long, u16::MAX).unwrap()),
            u16::MAX
        );
        assert_eq!(
            display_width(&ellipsize_start(&long, u16::MAX).unwrap()),
            u16::MAX
        );
    }
}
