//! Drawing: search field with pills, result tree with details in place, footer with hints or a message;
//! the suggestion list pops up below the search field.

use crate::display::{by, names};
use crate::outline::{self, Header, Item, Known, divider, duration, grouping_name, summary};
use koechel_api::{ArtistRef, Entity, EntityKind, GroupKey, Pill, RecordingDetail, RecordingRow, Role};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph};

use super::app::{App, Focus, Message, ResultView};

/// Suggestions shown at most (the popup scrolls).
const MAX_SUGGESTIONS: u16 = 10;

pub fn draw(app: &App, frame: &mut Frame) {
    let [search, results, footer] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(3), Constraint::Length(1)])
            .areas(frame.area());
    draw_search(app, frame, search);
    draw_results(app, frame, results);
    draw_footer(app, frame, footer);
    if app.focus == Focus::Search && !app.suggestions.is_empty() {
        draw_suggestions(app, frame, search);
    }
    if app.picker.is_some() {
        draw_picker(app, frame, results);
    }
}

fn focused_border(focused: bool) -> Style {
    if focused { Style::new().fg(Color::Cyan) } else { Style::new().fg(Color::DarkGray) }
}

fn kind_style(kind: EntityKind) -> Style {
    match kind {
        EntityKind::Artist => Style::new().fg(Color::Cyan),
        EntityKind::Work | EntityKind::Album | EntityKind::Recording => Style::new().fg(Color::Yellow),
    }
}

fn draw_search(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.focus == Focus::Search;
    let mut spans = vec![];
    for (pill, name) in &app.pills {
        let kind = pill.kind();
        spans.push(Span::styled(format!(" {} ", kind.as_str()), kind_style(kind).add_modifier(Modifier::REVERSED)));
        spans.push(Span::styled(format!(" {name} "), Style::new().add_modifier(Modifier::REVERSED)));
        spans.push(Span::raw(" "));
    }
    let prefix: usize = spans.iter().map(|s| s.width()).sum();
    if app.text.is_empty() && app.pills.is_empty() {
        spans.push(Span::styled("type to search: artists, works, albums", Style::new().dark_gray()));
    } else {
        spans.push(Span::raw(app.text.as_str()));
    }
    let block = Block::bordered().title(" Search ").border_style(focused_border(focused));
    let inner = block.inner(area);
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
    if focused {
        let x = inner.x as usize + prefix + Span::raw(app.text.as_str()).width();
        let x = x.min((inner.right().saturating_sub(1)) as usize) as u16;
        frame.set_cursor_position(Position::new(x, inner.y));
    }
}

fn draw_suggestions(app: &App, frame: &mut Frame, search: Rect) {
    let n = (app.suggestions.len() as u16).min(MAX_SUGGESTIONS);
    let width = search.width.saturating_sub(2).min(100);
    let pills = app.pill_list();
    let area = Rect::new(search.x + 1, search.bottom().saturating_sub(1), width, n + 2).intersection(frame.area());
    let items: Vec<ListItem> = app
        .suggestions
        .iter()
        .map(|s| {
            let kind = s.entity.pill().kind();
            let mut spans = vec![Span::raw(s.entity.name())];
            let by = by(&s.entity, &pills);
            if !by.is_empty() {
                spans.push(dim(format!(" ({by})")));
            }
            spans.extend([Span::raw("  "), Span::styled(kind.as_str(), kind_style(kind))]);
            ListItem::new(Line::from(spans))
        })
        .collect();
    let title = format!(" {} suggestion{} — Enter picks ", app.suggestions.len(), plural(app.suggestions.len()));
    let list = List::new(items)
        .block(Block::bordered().title(title).border_style(Style::new().fg(Color::Cyan)))
        .highlight_style(Style::new().reversed())
        .highlight_symbol("› ");
    let mut state = ListState::default().with_selected(Some(app.suggestion_index));
    frame.render_widget(Clear, area);
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_results(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.focus == Focus::Results;
    let mut title = format!(" Results: {} ", summary(&app.results.counts));
    if app.results.counts.indirect > 0 {
        title.push_str(&format!("── {} indirect ", app.results.counts.indirect));
    }
    if !app.grouping.is_empty() {
        title.push_str(&format!("── by {} ", grouping_name(&app.grouping)));
    }
    let block = Block::bordered().title(title).border_style(focused_border(focused));
    let pills = app.pill_list();
    if app.lines.is_empty() {
        let hint = if app.pills.is_empty() && app.text.trim().is_empty() { "nothing owned?" } else { "no results" };
        frame.render_widget(Paragraph::new(Span::styled(hint, Style::new().dark_gray())).block(block), area);
        return;
    }
    let width = block.inner(area).width as usize;
    // Drawn line by line: a `List` shows only whole items, so a row taller
    // than the area (an expanded box set) would leave it empty.
    let mut lines: Vec<Line> = vec![];
    let (mut top, mut end) = (0, 0);
    for (i, line) in app.lines.iter().enumerate() {
        let expansion = app.expanded.contains(&line.path).then(|| line.entity()).flatten();
        let expansion = expansion.and_then(|e| app.details.get(&e));
        let selected = focused && i == app.row_index;
        let mut head = outline_line(line, app.is_open(&line.path), selected, &pills, width);
        if selected {
            head = head.patch_style(Style::new().add_modifier(Modifier::REVERSED));
        }
        let start = lines.len();
        lines.push(head);
        // The track list is a bullet list, so that it does not read as
        // children with markers of their own.
        for mut l in expansion.map(detail_lines).unwrap_or_default() {
            l.spans.insert(0, Span::raw(INDENT.repeat(line.depth + 2)));
            lines.push(l);
        }
        if i == app.row_index {
            (top, end) = (start, lines.len());
        }
    }
    let height = block.inner(area).height as usize;
    let scroll = scroll_to_row(app.view.get().scroll, height, top, end).min(lines.len().saturating_sub(height));
    app.view.set(ResultView { scroll, height, row: app.row_index, top, end });
    let visible: Vec<Line> = lines.into_iter().skip(scroll).take(height).collect();
    frame.render_widget(Paragraph::new(visible).block(block), area);
}

/// The scroll position closest to `scroll` at which the row (lines
/// `top..end`) is entirely visible or, if it is taller than the area, fills it.
fn scroll_to_row(scroll: usize, height: usize, top: usize, end: usize) -> usize {
    let bottom = end.saturating_sub(height);
    scroll.clamp(top.min(bottom), top.max(bottom))
}

fn dim(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::new().dark_gray())
}

fn sep() -> Span<'static> {
    dim(" — ")
}

/// Per enclosing group.
const INDENT: &str = "  ";

/// One line of the result tree. Pills and enclosing groups are not repeated.
/// A recording names as many side performers as fit the line, all of them
/// when selected: there is no hover.
fn outline_line(line: &outline::Line, open: bool, selected: bool, pills: &[Pill], width: usize) -> Line<'static> {
    if selected {
        return outline_line_with(line, open, None, pills, width);
    }
    let short = outline_line_with(line, open, Some(0), pills, width);
    let room = width.saturating_sub(short.width());
    if room == 0 { short } else { outline_line_with(line, open, Some(room), pills, width) }
}

/// `room`: the columns side performers may take beyond their number; None: any.
fn outline_line_with(line: &outline::Line, open: bool, room: Option<usize>, pills: &[Pill], width: usize) -> Line<'static> {
    let selected = room.is_none();
    let indent = INDENT.repeat(line.depth);
    let known = line.known(pills);
    // Groups open and close; a recording is a leaf, its details are no
    // children.
    let (marker, spans) = match &line.item {
        Item::Divider(key) => {
            let label = format!("{indent}── {} ", divider(*key, pills));
            let rule = "─".repeat(width.saturating_sub(label.chars().count()));
            return Line::from(dim(label + &rule));
        }
        Item::Group(h) => {
            let marker = if open && !h.contents().nodes.is_empty() { "▾ " } else { "▸ " };
            (marker, group_spans(h, &known))
        }
        Item::Result(r) => {
            let row = row_spans(&r.row, &known, room);
            let s = match &line.heading {
                // The heading in place of the kind tag and what is known.
                Some(h) => {
                    let mut s = group_spans(h, &line.known_outside(pills));
                    if row.len() > 1 {
                        s.push(sep());
                        s.extend(row.into_iter().skip(1));
                    }
                    s
                }
                None => row,
            };
            // A recording with a track list to show is marked.
            (if line.tracklist().is_some() { "≡ " } else { "· " }, s)
        }
    };
    let mut all = vec![Span::raw(indent), Span::raw(marker)];
    all.extend(spans);
    if let Some(via) = line.via() {
        all.extend([sep(), Span::raw(via)]);
    }
    // The albums it is on, by title when selected.
    if let Some(albums) = line.albums(pills, selected) {
        all.extend([sep(), dim(albums)]);
    }
    Line::from(all)
}

fn kind_span(kind: &'static str) -> Span<'static> {
    Span::styled(format!("{kind} "), Style::new().magenta())
}

fn group_spans(h: &Header, known: &Known) -> Vec<Span<'static>> {
    let mut s = vec![];
    for (i, step) in h.shown(known).into_iter().enumerate() {
        if i > 0 {
            s.push(dim(" › "));
        }
        // Each step says what it is; only albums are tagged, as in rows.
        if matches!(step.step.keys[0], Entity::Album(_)) {
            s.push(kind_span("album"));
        }
        if !step.composers.is_empty() {
            s.push(Span::raw(format!("{}: ", step.composers)));
        }
        s.push(Span::styled(step.name, Style::new().bold()));
        if !step.by.is_empty() {
            s.extend([sep(), Span::raw(step.by)]);
        }
        if let Some(y) = step.year {
            s.extend([sep(), dim(y.to_string())]);
        }
    }
    if let Some(v) = h.album().and_then(|a| a.owned_via.clone()) {
        s.extend([sep(), Span::styled(format!("via {v}"), Style::new().green())]);
    }
    let note = h.note();
    if !note.is_empty() {
        s.extend([sep(), Span::styled(note, Style::new().green())]);
    }
    if let Some(l) = h.album().and_then(|a| a.length_ms) {
        s.extend([sep(), dim(duration(l))]);
    }
    s
}

/// Side performers within `room` columns beyond their number: all of them,
/// else the first ones and the number of the others, else only their number.
fn side_text(p: &RecordingRow, side: &[&ArtistRef], room: Option<usize>) -> String {
    let named: Vec<String> = side
        .iter()
        .map(|a| match p.instruments(a, &[Role::Side]).join(", ") {
            i if i.is_empty() => a.name.clone(),
            i => format!("{} ({i})", a.name),
        })
        .collect();
    let others = |n: usize| format!("{n} other{}", plural(n));
    let count = format!("with {}", others(side.len()));
    for n in (1..=named.len()).rev() {
        let rest = named.len() - n;
        let rest = if rest > 0 { format!(" and {}", others(rest)) } else { String::new() };
        let s = format!("with {}{rest}", named[..n].join(", "));
        if room.is_none_or(|r| Span::raw(s.as_str()).width() <= count.len() + r) {
            return s;
        }
    }
    count
}

fn row_spans(p: &RecordingRow, known: &Known, room: Option<usize>) -> Vec<Span<'static>> {
    let shown = known.credits(p);
    let mut parts: Vec<Vec<Span>> = vec![];
    if shown.title {
        let mut title = vec![];
        if !shown.composers.is_empty() {
            title.push(Span::raw(format!("{}: ", names(&shown.composers, ", "))));
        }
        title.push(Span::styled(p.work.clone(), Style::new().bold()));
        parts.push(title);
    }
    if !shown.performers.is_empty() {
        parts.push(vec![Span::raw(names(&shown.performers, " / "))]);
    }
    if !shown.side.is_empty() {
        let side = side_text(p, &shown.side, room);
        match parts.last_mut() {
            Some(last) => last.push(dim(format!(" {side}"))),
            None => parts.push(vec![dim(side)]),
        }
    }
    if let Some(y) = shown.year {
        parts.push(vec![dim(y.to_string())]);
    }
    if let Some(l) = p.length_ms {
        parts.push(vec![dim(duration(l))]);
    }
    let mut s = vec![kind_span("rec  ")];
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            s.push(sep());
        }
        s.extend(part);
    }
    s
}

/// The grouping popup, at the right so that it does not cover what it changes.
fn draw_picker(app: &App, frame: &mut Frame, results: Rect) {
    let mut lines: Vec<Line> = GroupKey::ALL
        .into_iter()
        .map(|key| {
            let c = key.letter();
            let place = app.grouping.iter().position(|k| *k == key).map_or(" ".into(), |i| (i + 1).to_string());
            Line::from(vec![Span::styled(format!(" {c} "), Style::new().bold()), Span::raw(format!("{:<10}", key.as_str())), dim(place)])
        })
        .collect();
    lines.push(Line::from(vec![Span::styled(" n ", Style::new().bold()), Span::raw("none")]));
    let x = results.right().saturating_sub(23).max(results.x);
    let area = Rect::new(x, results.y, 22, lines.len() as u16 + 2).intersection(frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Group by ").border_style(Style::new().fg(Color::Cyan));
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// A recording's details: its track list (D53). The line names its albums
/// and side performers.
fn detail_lines(p: &RecordingDetail) -> Vec<Line<'static>> {
    let mut out = vec![];
    let len = |ms: Option<i64>| ms.map_or(String::new(), duration);
    for r in &p.tracks {
        out.push(Line::from(vec![dim("• "), Span::raw(r.title.clone()), Span::raw("  "), dim(len(r.length_ms))]));
    }
    out
}

fn draw_footer(app: &App, frame: &mut Frame, area: Rect) {
    let line = match &app.message {
        Some(Message::Info(m)) => Line::from(Span::styled(m.clone(), Style::new().green())),
        Some(Message::Error(m)) => Line::from(Span::styled(m.clone(), Style::new().red())),
        None => {
            let keys: &[(&str, &str)] = match app.focus {
                _ if app.picker.is_some() => &[("a/w/c/p", "group, again to nest"), ("n", "none"), ("Enter", "done"), ("Esc", "revert")],
                Focus::Search if !app.suggestions.is_empty() => &[("↑↓", "choose"), ("Enter", "pick"), ("Esc", "close"), ("Tab", "results")],
                Focus::Search => &[("⌫", "drop pill"), ("Tab/↓/Enter", "results"), ("^G", "group"), ("^C", "quit")],
                Focus::Results => &[
                    ("↑↓", "move"), ("→", "open"), ("←", "close"), ("Enter", "tracks"), ("^G", "group"),
                    ("Esc", "search"), ("^C", "quit"),
                ],
            };
            let mut spans = vec![];
            for (k, what) in keys {
                spans.push(Span::styled(format!(" {k}"), Style::new().bold()));
                spans.push(dim(format!(" {what} ")));
            }
            Line::from(spans)
        }
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
