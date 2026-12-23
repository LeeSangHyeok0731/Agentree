use std::collections::HashMap;
use std::time::Instant;

use agentree_core::display::{
    PR_ROWS, activity_sections, elapsed, format_cost, format_duration, format_tokens, plain,
    project_name, short_model, status_label, status_symbol, token_line, versioned_model,
};
use agentree_core::stats::{
    SessionStats, bar_cells, interval, session_stats, time_range, total_tokens,
};
use agentree_core::{Node, NodeKind, Status, TokenUsage};
use chrono::{DateTime, Local, Utc};
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Widget, Wrap};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use agentree_core::conversation::{Entry, EntryKind};

use crate::app::{App, Conversation, Row, UpdateState, View, scroll_offset};
use crate::dump::{ALL_EMPTY_MESSAGE, EMPTY_MESSAGE};
use crate::search::{self, TextLine};
use crate::topdown::{self, Placed};

/// 활성만 보기에서 보일 세션이 없을 때의 안내.
pub const ACTIVE_EMPTY_MESSAGE: &str =
    "실행 중인 세션이 없습니다. a 키를 누르면 전체 세션을 봅니다.";
const KEYS_HELP: &str = " ↑↓ 이동  ←→ 접기/펼치기  Enter 대화  a 전체/활성  v 보기  p 프로젝트  n 알림  c 업데이트  q 종료";
const TOPDOWN_HELP: &str = " ↑↓ 부모/자식  ←→ 옆  Space 접기  Enter 대화  a 전체/활성  v 보기  p 프로젝트  n 알림  c 업데이트  q 종료";
/// "최신 버전입니다" 같은 확인 결과를 보여주는 시간.
const UPDATE_RESULT_FOR: std::time::Duration = std::time::Duration::from_secs(5);
const CONVERSATION_HELP: &str = " ↑↓ PgUp/PgDn Home/End 스크롤  / 찾기  Esc 닫기";
/// 도구 결과는 이 줄 수까지만 보여준다.
const RESULT_LINES: usize = 8;

pub fn render(frame: &mut Frame, app: &App, now: DateTime<Utc>, instant: Instant) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let place = if app.all_projects {
        "켜져 있는 모든 프로젝트"
    } else {
        &app.project
    };
    frame.render_widget(
        Paragraph::new(format!(" Agentree · {place}"))
            .style(Style::new().add_modifier(Modifier::BOLD)),
        header,
    );
    let dim = Style::new().fg(Color::DarkGray);
    if let Some(c) = &app.conversation {
        render_conversation(frame, c, body);
        frame.render_widget(Paragraph::new(conversation_help(c)).style(dim), footer);
        return;
    }
    let [tree_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(body);
    render_tree(frame, app, now, instant, tree_area);
    render_detail(frame, app, now, detail_area);

    let mut right = Vec::new();
    if let Some(e) = &app.error {
        let red = Style::new().fg(Color::Red);
        right.push(Span::styled(format!("{} ", shorten(e)), red));
    }
    if let Some(n) = update_notice(&app.update, instant) {
        right.push(Span::styled(n, Style::new().fg(Color::Yellow)));
    }
    if app.snapshot.warnings > 0 {
        right.push(Span::styled(
            format!("경고 {} ", app.snapshot.warnings),
            dim,
        ));
    }
    let right = Line::from(right);
    let [help_area, right_area] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(right.width() as u16)])
            .areas(footer);
    let help = if app.view == View::TopDown {
        TOPDOWN_HELP
    } else {
        KEYS_HELP
    };
    frame.render_widget(Paragraph::new(help).style(dim), help_area);
    frame.render_widget(Paragraph::new(right), right_area);
}

/// 업데이트 오류는 이 글자 수까지만 보여준다.
const UPDATE_ERROR_CHARS: usize = 40;

/// 아래 줄 오른쪽에 띄우는 새 버전 알림.
pub fn update_notice(state: &UpdateState, now: Instant) -> Option<String> {
    let recent = |t: &Instant| now.saturating_duration_since(*t) < UPDATE_RESULT_FOR;
    Some(match state {
        UpdateState::Checking => "업데이트 확인 중… ".to_owned(),
        UpdateState::UpToDate(t) if recent(t) => {
            format!("최신 버전입니다 (v{}) ", crate::update::CURRENT)
        }
        UpdateState::Disabled(t) if recent(t) => {
            "이 빌드에서는 업데이트를 확인하지 않습니다 ".to_owned()
        }
        UpdateState::Idle | UpdateState::UpToDate(_) | UpdateState::Disabled(_) => return None,
        UpdateState::CheckFailed(e) => format!("확인 실패: {} · c 다시 확인 ", shorten(e)),
        UpdateState::Available(r) => format!("새 버전 v{} · u 업데이트 ", r.version),
        UpdateState::Manual(v) => format!("새 버전 v{v} · Release에서 받아 설치하세요 "),
        UpdateState::Installing(r) => format!("v{} 받는 중… ", r.version),
        UpdateState::Failed(_, e) => format!("업데이트 실패: {} · u 다시 시도 ", shorten(e)),
    })
}

fn shorten(e: &str) -> String {
    let mut short: String = e.chars().take(UPDATE_ERROR_CHARS).collect();
    if short.len() < e.len() {
        short.push('…');
    }
    short
}

fn render_tree(frame: &mut Frame, app: &App, now: DateTime<Utc>, instant: Instant, area: Rect) {
    let mode = if app.active_only {
        "활성만"
    } else {
        "전체"
    };
    let bell = if app.notify { "· 알림 " } else { "" };
    let title = format!(" 세션 · {mode} · {} {bell}", app.view.label());
    let block = Block::bordered().title(title);
    let mut inner = block.inner(area);
    frame.render_widget(block, area);

    // 요약 보기: 선택한 노드가 속한 세션의 통계를 트리 위에 둔다
    if app.view == View::Summary
        && let Some(session) = app.selected_session()
    {
        let lines = summary_lines(&session_stats(session, now), inner.width as usize);
        let h = (lines.len() as u16 + 1).min(inner.height.saturating_sub(1));
        let [top, rest] =
            Layout::vertical([Constraint::Length(h), Constraint::Min(1)]).areas(inner);
        frame.render_widget(Paragraph::new(lines), top);
        inner = rest;
    }

    let rows = app.rows();
    if rows.is_empty() {
        // 전체 보기에서 행이 비는 것은 세션이 아예 없을 때뿐이다
        let message = if app.snapshot.sessions.is_empty() && app.all_projects {
            ALL_EMPTY_MESSAGE
        } else if app.snapshot.sessions.is_empty() {
            EMPTY_MESSAGE
        } else {
            ACTIVE_EMPTY_MESSAGE
        };
        frame.render_widget(Paragraph::new(message).wrap(Wrap { trim: true }), inner);
        return;
    }
    let selected = app.selected_index(&rows);
    if app.view == View::TopDown {
        render_topdown(frame, app, &rows, selected, instant, inner);
        return;
    }
    let height = inner.height.max(1) as usize;
    // 이전 위치를 유지하고, 선택이 창을 벗어날 때만 스크롤
    let offset = scroll_offset(app.scroll.get(), selected, rows.len(), height);
    app.scroll.set(offset);
    // 타임라인: 행마다 자기 세션의 시간 범위를 쓴다
    let mut ranges = Vec::with_capacity(rows.len());
    let mut current = None;
    for row in &rows {
        if row.parent.is_none() {
            current = time_range(row.node, now);
        }
        ranges.push(current);
    }
    let width = inner.width as usize;
    let lines: Vec<Line> = rows
        .iter()
        .enumerate()
        .skip(offset)
        .take(height)
        .map(|(i, row)| {
            let spans = if app.view == View::Timeline {
                timeline_spans(row, ranges[i], now, width)
            } else {
                label_spans(row, false)
            };
            highlight(
                Line::from(spans),
                i == selected,
                app.is_flashing(&row.node.id, instant),
            )
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

/// 상자 높이: 테두리 두 줄과 글 두 줄.
const BOX_H: i32 = 4;
/// 다음 깊이까지의 줄 수. 상자 사이에 연결선 한 줄이 들어간다.
const LEVEL_H: i32 = BOX_H + 1;
/// 상자 안 글의 최소·최대 폭.
const BOX_TEXT: (usize, usize) = (8, 20);
/// 글 양옆의 테두리와 여백.
const BOX_PAD: usize = 4;

/// 나무 보기: 세션을 맨 위에 두고 상자와 선으로 아래로 펼친다.
fn render_topdown(
    frame: &mut Frame,
    app: &App,
    rows: &[Row],
    selected: usize,
    instant: Instant,
    area: Rect,
) {
    let labels: Vec<[Line; 2]> = rows.iter().map(box_lines).collect();
    let mut index = HashMap::new();
    let mut nodes = Vec::with_capacity(rows.len());
    for (i, (row, label)) in rows.iter().zip(&labels).enumerate() {
        let text = label[0].width().max(label[1].width());
        let width = text.clamp(BOX_TEXT.0, BOX_TEXT.1) + BOX_PAD;
        let parent = row.parent.and_then(|p| index.get(p).copied());
        nodes.push((parent, width as u16));
        index.insert(row.node.id.as_str(), i);
    }
    let sizes: Vec<_> = nodes.iter().map(|&(p, w)| (p, i32::from(w))).collect();
    let tree = topdown::layout(&sizes);

    let top = |b: &Placed| i32::try_from(b.level).unwrap_or(i32::MAX / LEVEL_H) * LEVEL_H;
    let sel = tree.boxes[selected];
    let (view_w, view_h) = (i32::from(area.width), i32::from(area.height));
    let bottom = tree.boxes.iter().map(|b| top(b) + BOX_H).max().unwrap_or(0);
    let (x, y) = app.topdown_scroll.get();
    let x = topdown::reveal(x, (sel.left(), sel.right()), tree.width, view_w, true);
    let y = topdown::reveal(y, (top(&sel), top(&sel) + BOX_H), bottom, view_h, false);
    app.topdown_scroll.set((x, y));

    let buf = frame.buffer_mut();
    let line = Style::new().fg(Color::DarkGray);
    for (i, b) in tree.boxes.iter().enumerate() {
        let (left, box_top) = (b.left() - x, top(b) - y);
        let kids = &tree.children[i];
        // 상자는 작은 버퍼에 그린 뒤 화면에 걸친 칸만 옮긴다
        if left < view_w && left + b.width > 0 && box_top < view_h && box_top + BOX_H > 0 {
            let look = Look {
                selected: i == selected,
                flashing: app.is_flashing(&rows[i].node.id, instant),
                up: rows[i].parent.is_some(),
                down: !kids.is_empty(),
            };
            let cells = draw_box(&labels[i], nodes[i].1, look);
            blit(&cells, buf, area, left, box_top);
        }
        // 자식들로 갈라지는 연결선 한 줄
        let (Some(&first), Some(&last)) = (kids.first(), kids.last()) else {
            continue;
        };
        let row_y = box_top + BOX_H;
        if row_y < 0 || row_y >= view_h {
            continue;
        }
        let (from, to) = (tree.boxes[first].center, tree.boxes[last].center);
        let mut turns = kids.iter().map(|&k| tree.boxes[k].center).peekable();
        for cx in from..=to {
            let down = turns.next_if_eq(&cx).is_some();
            if cx < x || cx >= x + view_w {
                continue;
            }
            let symbol = match (cx == b.center, down, cx > from, cx < to) {
                (true, true, true, true) => "┼",
                (true, false, _, _) => "┴",
                (true, true, _, _) => "│",
                (false, true, true, true) => "┬",
                (false, true, false, _) => "┌",
                (false, true, true, false) => "┐",
                (false, false, _, _) => "─",
            };
            buf.set_string(
                area.x + (cx - x) as u16,
                area.y + row_y as u16,
                symbol,
                line,
            );
        }
    }
}

/// 상자의 상태와 연결선이 닿는 쪽.
#[derive(Clone, Copy)]
struct Look {
    selected: bool,
    flashing: bool,
    up: bool,
    down: bool,
}

/// 상자 안의 두 줄: 상태·모델·접힘 표시, 그리고 제목이나 설명.
fn box_lines(row: &Row) -> [Line<'static>; 2] {
    let n = row.node;
    let model = n.model.as_deref().map_or("?", short_model).to_owned();
    let color = model_color(&model);
    let mut head = vec![
        Span::styled(status_symbol(n).to_string(), status_style(n)),
        Span::raw(" "),
        Span::styled(model, Style::new().fg(color)),
    ];
    if row.collapsed {
        head.push(Span::styled(
            format!(" ▸{}", row.hidden),
            Style::new().fg(Color::DarkGray),
        ));
    }
    let name = match n.kind {
        NodeKind::Session => {
            let title = n.title.as_deref().unwrap_or("세션");
            project_name(n).map_or_else(|| title.to_owned(), |p| format!("{p} · {title}"))
        }
        NodeKind::Subagent => n
            .description
            .as_deref()
            .or(n.agent_type.as_deref())
            .unwrap_or("서브에이전트")
            .to_owned(),
    };
    [Line::from(head), Line::raw(ellipsize(&name, BOX_TEXT.1))]
}

/// 폭을 넘으면 잘라 `…`를 붙인다. 줄바꿈 같은 제어 문자는 공백으로 바꾼다.
fn ellipsize(text: &str, width: usize) -> String {
    let text = plain(text);
    if text.width() <= width {
        return text;
    }
    let mut out = String::new();
    let mut used = 1; // …
    for ch in text.chars() {
        used += ch.width().unwrap_or(0);
        if used > width {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

fn draw_box(label: &[Line<'static>; 2], width: u16, look: Look) -> Buffer {
    let area = Rect::new(0, 0, width, BOX_H as u16);
    let mut buf = Buffer::empty(area);
    let border = if look.selected {
        Style::new()
    } else {
        Style::new().fg(Color::DarkGray)
    };
    Block::bordered()
        .border_style(border)
        .render(area, &mut buf);
    if look.up {
        buf.set_string(width / 2, 0, "┴", border);
    }
    if look.down {
        buf.set_string(width / 2, area.height - 1, "┬", border);
    }
    for (y, line) in (1..).zip(label) {
        buf.set_line(2, y, line, width.saturating_sub(BOX_PAD as u16));
    }
    if let Some(style) = highlight_style(look.selected, look.flashing) {
        buf.set_style(area, style);
    }
    buf
}

/// `src`를 화면의 (left, top)에 옮긴다. 화면 밖 칸은 버리고, 경계에 걸린 두 칸짜리 글자는 공백으로 둔다.
fn blit(src: &Buffer, dst: &mut Buffer, area: Rect, left: i32, top: i32) {
    let (view_w, view_h) = (i32::from(area.width), i32::from(area.height));
    for sy in 0..src.area.height {
        let y = top + i32::from(sy);
        if y < 0 || y >= view_h {
            continue;
        }
        for sx in 0..src.area.width {
            let x = left + i32::from(sx);
            if x < 0 || x >= view_w {
                continue;
            }
            let mut cell = src[(sx, sy)].clone();
            if x + i32::from(cell.symbol().width() as u16) > view_w {
                cell.set_symbol(" ");
            }
            dst[(area.x + x as u16, area.y + y as u16)] = cell;
        }
    }
}

/// 타임라인 한 줄: 이름 칸(폭의 45%, 최대 40칸) + 막대 칸.
fn timeline_spans(
    row: &Row,
    range: Option<(DateTime<Utc>, DateTime<Utc>)>,
    now: DateTime<Utc>,
    width: usize,
) -> Vec<Span<'static>> {
    let label_w = (width * 45 / 100).clamp(10, 40).min(width);
    let bar_w = width.saturating_sub(label_w + 1);
    let mut spans = fit(label_spans(row, true), label_w);
    spans.push(Span::raw(" "));
    let dim = Style::new().fg(Color::DarkGray);
    let Some(range) = range else {
        return spans;
    };
    if row.parent.is_none() {
        // 세션 행: 범위의 시작 시각과 길이
        let start = range.0.with_timezone(&Local).format("%H:%M:%S");
        let text = format!("{start} · {}", format_duration(range.1 - range.0));
        spans.extend(fit(vec![Span::styled(text, dim)], bar_w));
        return spans;
    }
    let cells = interval(row.node, now).and_then(|span| bar_cells(range, span, bar_w));
    if let Some((start, len)) = cells {
        spans.push(Span::raw(" ".repeat(start)));
        spans.push(Span::styled("█".repeat(len), status_style(row.node)));
    }
    spans
}

/// 폭에 맞게 자르고 남는 칸은 공백으로 채운다.
fn fit(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    let mut used = 0;
    for sp in spans {
        let mut text = String::new();
        for ch in sp.content.chars() {
            let w = ch.width().unwrap_or(0);
            if used + w > width {
                break;
            }
            used += w;
            text.push(ch);
        }
        let full = text.len() == sp.content.len();
        out.push(Span::styled(text, sp.style));
        if !full {
            break;
        }
    }
    if used < width {
        out.push(Span::raw(" ".repeat(width - used)));
    }
    out
}

/// 요약 블록: 에이전트 수·동시 최대·깊이, 모델별 막대, 상태별 수.
fn summary_lines(st: &SessionStats, width: usize) -> Vec<Line<'static>> {
    let dim = Style::new().fg(Color::DarkGray);
    let mut lines = vec![Line::from(vec![
        Span::styled("에이전트 ", dim),
        Span::raw(st.agents.to_string()),
        Span::styled(" · 동시 최대 ", dim),
        Span::raw(st.max_concurrent.to_string()),
        Span::styled(" · 깊이 ", dim),
        Span::raw(st.max_depth.to_string()),
    ])];
    let most = st.models.first().map_or(1, |m| m.1).max(1);
    let bar_max = (width / 4).clamp(4, 12);
    let mut models = Vec::new();
    for (name, count) in &st.models {
        let len = (count * bar_max).div_ceil(most).max(1);
        models.push(Span::styled(
            format!("{name} "),
            Style::new().fg(model_color(name)),
        ));
        models.push(Span::styled(
            "█".repeat(len),
            Style::new().fg(model_color(name)),
        ));
        models.push(Span::raw(format!(" {count}  ")));
    }
    if models.is_empty() {
        models.push(Span::styled("서브에이전트 없음", dim));
    }
    lines.push(Line::from(models));
    let mut status = vec![
        Span::styled(
            "●",
            Style::new().fg(Color::Green).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(" {}", st.running)),
    ];
    for (sym, count, color) in [
        ("✓", st.done, Color::Blue),
        ("○", st.ended, Color::DarkGray),
        ("?", st.unknown, Color::Yellow),
    ] {
        if count > 0 {
            status.push(Span::raw("  "));
            status.push(Span::styled(sym, Style::new().fg(color)));
            status.push(Span::raw(format!(" {count}")));
        }
    }
    lines.push(Line::from(status));
    if let Some(v) = token_line(&st.tokens) {
        for l in wrap(&format!("토큰 {v}"), width.max(1)) {
            lines.push(Line::styled(l, dim));
        }
    }
    lines
}

/// 트리 한 줄의 이름 부분. compact면 서브에이전트를 설명(없으면 역할) 하나로 줄인다.
fn label_spans(row: &Row, compact: bool) -> Vec<Span<'static>> {
    let n = row.node;
    let model = n
        .model
        .as_deref()
        .map(short_model)
        .unwrap_or("?")
        .to_owned();
    let mut spans = vec![
        Span::raw(row.prefix.clone()),
        Span::styled(status_symbol(n).to_string(), status_style(n)),
        Span::raw(" "),
        Span::styled(format!("[{model}]"), Style::new().fg(model_color(&model))),
    ];
    // 접힘 표시는 제목보다 앞에 두어 긴 제목에 밀려 잘리지 않게 한다
    if row.collapsed {
        spans.push(Span::styled(
            format!(" ▸{}", row.hidden),
            Style::new().fg(Color::DarkGray),
        ));
    }
    // 세션은 제목, 서브에이전트는 "역할 — 설명" (--dump와 같은 모양)
    if n.kind == NodeKind::Session {
        if let Some(p) = project_name(n) {
            let sep = if n.title.is_some() { " ·" } else { "" };
            spans.push(Span::styled(
                format!(" {p}{sep}"),
                Style::new().fg(Color::Cyan),
            ));
        }
        if let Some(t) = &n.title {
            spans.push(Span::raw(format!(" {t}")));
        }
    } else if compact {
        if let Some(t) = n.description.as_ref().or(n.agent_type.as_ref()) {
            spans.push(Span::raw(format!(" {t}")));
        }
    } else {
        if let Some(r) = &n.agent_type {
            spans.push(Span::raw(format!(" {r}")));
        }
        if let Some(d) = &n.description {
            spans.push(Span::styled(
                format!(" — {d}"),
                Style::new().fg(Color::DarkGray),
            ));
        }
    }
    spans
}

fn highlight(line: Line<'static>, selected: bool, flashing: bool) -> Line<'static> {
    match highlight_style(selected, flashing) {
        Some(style) => line.style(style),
        None => line,
    }
}

fn highlight_style(selected: bool, flashing: bool) -> Option<Style> {
    match (selected, flashing) {
        // 선택(반전)과 새 노드(노랑+굵게)를 함께 보이게
        (true, true) => Some(
            Style::new()
                .fg(Color::Yellow)
                .add_modifier(Modifier::REVERSED | Modifier::BOLD),
        ),
        (true, false) => Some(Style::new().add_modifier(Modifier::REVERSED)),
        (false, true) => Some(Style::new().bg(Color::Yellow).fg(Color::Black)),
        (false, false) => None,
    }
}

fn status_style(n: &Node) -> Style {
    if n.orphan {
        return Style::new().fg(Color::Yellow);
    }
    if n.waiting {
        return Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD);
    }
    match n.status {
        Status::Running => Style::new().fg(Color::Green).add_modifier(Modifier::BOLD),
        Status::Done => Style::new().fg(Color::Blue),
        Status::Ended => Style::new().fg(Color::DarkGray),
        Status::Unknown => Style::new().fg(Color::Yellow),
    }
}

/// 모델 계열(줄임명)별 색.
pub fn model_color(short: &str) -> Color {
    match short {
        "opus" => Color::Magenta,
        "sonnet" => Color::Cyan,
        "haiku" => Color::Green,
        "fable" => Color::Yellow,
        _ => Color::Gray,
    }
}

fn render_detail(frame: &mut Frame, app: &App, now: DateTime<Utc>, area: Rect) {
    let block = Block::bordered().title(" 상세 ");
    match app.selected_node() {
        Some(n) => {
            let inner = block.inner(area);
            let lines = detail_lines(n, now, inner.width.into());
            let text = Paragraph::new(squeeze(lines, inner.height.into()));
            frame.render_widget(text.block(block), area);
        }
        None => frame.render_widget(block, area),
    }
}

/// 대화 보기 제목에 쓸 노드 이름.
pub fn node_title(n: &Node) -> String {
    match n.kind {
        NodeKind::Session => n.title.clone().unwrap_or_else(|| "세션".into()),
        NodeKind::Subagent => match (&n.agent_type, &n.description) {
            (Some(t), Some(d)) => format!("{t} — {d}"),
            (Some(x), None) | (None, Some(x)) => x.clone(),
            (None, None) => "서브에이전트".into(),
        },
    }
}

fn render_conversation(frame: &mut Frame, c: &Conversation, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let height = area.height.saturating_sub(2) as usize;
    let line = |line| TextLine { line, cont: false };
    let lines = match &c.entries {
        Ok(es) if es.is_empty() => vec![line(Line::raw("대화 내용이 없습니다."))],
        Ok(es) => conversation_lines(es, width),
        Err(e) => vec![line(Line::styled(e.clone(), Style::new().fg(Color::Red)))],
    };
    let max = lines.len().saturating_sub(height);
    let mut top = c.scroll.get().min(max);
    let matches = search::find(&lines, &c.search.query);
    if let Some(target) = c.search.settle(&matches)
        && !(top..top + height).contains(&target)
    {
        top = target.saturating_sub(height / 2).min(max);
    }
    c.scroll.set(top);
    c.page.set(height.max(1));
    c.at_end.set(top == max);
    let mut marks: HashMap<usize, Vec<_>> = HashMap::new();
    for (i, m) in matches.iter().enumerate() {
        for (l, range) in m {
            let mark = (range.clone(), i == c.search.current.get());
            marks.entry(*l).or_default().push(mark);
        }
    }
    let shown: Vec<Line> = lines
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(i, l)| match marks.get(&i) {
            Some(m) => search::paint(&l.line, m),
            None => l.line.clone(),
        })
        .collect();
    let pos = if lines.is_empty() {
        String::new()
    } else {
        format!(" {}/{} ", (top + height).min(lines.len()), lines.len())
    };
    let block = Block::bordered()
        .title(format!(" 대화 · {} ", c.title))
        .title_bottom(Line::from(pos).right_aligned());
    frame.render_widget(Paragraph::new(shown).block(block), area);
}

/// 대화 보기의 아래 줄. 찾는 중이면 검색어와 일치 수를 보여준다.
fn conversation_help(c: &Conversation) -> String {
    let s = &c.search;
    let at = match s.count.get() {
        _ if s.query.is_empty() => String::new(),
        0 => "없음".to_owned(),
        n => format!("{}/{n}", s.current.get() + 1),
    };
    if s.typing {
        format!(" 찾기: {}▏ {at}  Enter 확정  Esc 취소", s.query)
    } else if s.query.is_empty() {
        CONVERSATION_HELP.to_owned()
    } else {
        format!(" 찾기: {} {at}  n 다음  N 이전  Esc 지우기", s.query)
    }
}

/// 대화 항목을 width 칸에 맞춰 줄로 편다.
pub fn conversation_lines(entries: &[Entry], width: usize) -> Vec<TextLine> {
    let dim = Style::new().fg(Color::DarkGray);
    let red = Style::new().fg(Color::Red);
    let mut out: Vec<TextLine> = Vec::new();
    let whole = |line| TextLine { line, cont: false };
    let time = |e: &Entry| {
        e.at.map(|t| t.with_timezone(&Local).format(" %H:%M:%S").to_string())
            .unwrap_or_default()
    };
    // 들여쓰기와 스타일을 주고 본문을 감싼다. limit 줄을 넘으면 자른다.
    let body = |out: &mut Vec<TextLine>,
                text: &str,
                indent: usize,
                style: Style,
                limit: usize,
                truncated: bool| {
        let pad = " ".repeat(indent);
        let mut wrapped = wrap_parts(text, width.saturating_sub(indent).max(1));
        let cut = wrapped.len() > limit;
        wrapped.truncate(limit);
        for (l, cont) in wrapped {
            let line = Line::from(vec![Span::raw(pad.clone()), Span::raw(l)]).style(style);
            out.push(TextLine { line, cont });
        }
        if cut || truncated {
            out.push(whole(Line::styled(format!("{pad}… (잘림)"), dim)));
        }
    };
    for e in entries {
        match e.kind {
            EntryKind::User | EntryKind::Assistant => {
                let (mark, who, color) = if e.kind == EntryKind::User {
                    ("▶ ", "지시", Color::Cyan)
                } else {
                    ("◆ ", "Claude", Color::Green)
                };
                if !out.is_empty() {
                    out.push(whole(Line::raw("")));
                }
                out.push(whole(Line::from(vec![
                    Span::styled(
                        format!("{mark}{who}"),
                        Style::new().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(time(e), dim),
                ])));
                body(&mut out, &e.text, 2, Style::new(), usize::MAX, e.truncated);
            }
            EntryKind::ToolCall => {
                let first = e.text.lines().next().unwrap_or("");
                let mut spans = vec![
                    Span::raw("  "),
                    Span::styled(format!("⚙ {}", e.label), Style::new().fg(Color::Yellow)),
                    Span::raw(" "),
                    Span::styled(first.to_owned(), dim),
                ];
                spans = fit(spans, width);
                out.push(whole(Line::from(spans)));
            }
            EntryKind::ToolResult => {
                let style = if e.error { red } else { dim };
                let text = if e.text.is_empty() {
                    "(결과 없음)"
                } else {
                    &e.text
                };
                body(&mut out, text, 4, style, RESULT_LINES, e.truncated);
            }
            EntryKind::Hook => {
                let first = e.text.lines().next().unwrap_or("");
                out.push(whole(Line::from(fit(
                    vec![Span::styled(format!("  ⚠ 훅 {} {first}", e.label), red)],
                    width,
                ))));
            }
            EntryKind::Interrupt => {
                out.push(whole(Line::styled(format!("  ⏹ {}", e.text), red)));
            }
            EntryKind::Compact => {
                out.push(whole(Line::raw("")));
                out.push(whole(Line::styled(format!("── {} ──", e.text), dim)));
            }
            EntryKind::Omitted => {
                out.push(whole(Line::styled(format!("  … {}", e.text), dim)));
            }
        }
    }
    out
}

/// 글자 폭 기준으로 줄을 감싼다. 원래 줄바꿈은 지킨다.
fn wrap(text: &str, width: usize) -> Vec<String> {
    wrap_parts(text, width).into_iter().map(|p| p.0).collect()
}

/// `wrap`과 같고, 앞줄에서 이어지는 줄인지도 알려준다.
fn wrap_parts(text: &str, width: usize) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim_end().replace('\t', "    ");
        let mut cur = String::new();
        let mut w = 0;
        let mut cont = false;
        for ch in raw.chars() {
            let cw = ch.width().unwrap_or(0);
            if w + cw > width && !cur.is_empty() {
                out.push((std::mem::take(&mut cur), cont));
                cont = true;
                w = 0;
            }
            cur.push(ch);
            w += cw;
        }
        out.push((cur, cont));
    }
    out
}

/// 상세 패널의 표를 이 폭까지만 넓힌다. 더 넓으면 이름과 숫자가 멀어져 읽기 어렵다.
const TABLE_W: usize = 44;
/// 숫자 칸의 폭 ("120.0k", "합계"와 앞 여백).
const NUM_W: usize = 9;

/// 상세 패널 내용. 항목마다 한 줄이고 줄을 나누지 않아서, 값이 길어져도 아래가 밀리지 않는다.
pub fn detail_lines(n: &Node, now: DateTime<Utc>, width: usize) -> Vec<Line<'static>> {
    let dim = Style::new().fg(Color::DarkGray);
    // 라벨 폭을 4칸으로 맞춘다
    let value_w = width.saturating_sub(6);
    let field = |label: &str, value: &str| {
        let pad = " ".repeat(4usize.saturating_sub(label.width()));
        Line::from(vec![
            Span::styled(format!("{label}{pad}  "), dim),
            Span::raw(ellipsize(value, value_w)),
        ])
    };
    let table_w = width.min(TABLE_W);
    // 이름은 왼쪽, 숫자는 오른쪽 끝에 맞춘다. 이름이 길면 이름을 자른다.
    let row = |name: Span<'static>, bad: &str, numbers: &[String], style: Style| {
        let numbers: String = numbers.iter().map(|v| pad_left(v, NUM_W)).collect();
        let bad = if bad.is_empty() {
            String::new()
        } else {
            format!(" {bad}")
        };
        let name_w = table_w.saturating_sub(numbers.width() + bad.width());
        let text = ellipsize(&name.content, name_w);
        let gap = " ".repeat(name_w.saturating_sub(text.width()));
        Line::from(vec![
            Span::styled(text, name.style),
            Span::raw(gap),
            Span::styled(bad, Style::new().fg(Color::Red)),
            Span::styled(numbers, style),
        ])
    };
    let head = Style::new().add_modifier(Modifier::BOLD);
    let dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "-".into());
    let mut status = status_label(n).to_owned();
    if n.orphan {
        status.push_str(" · 부모 불명");
    }
    let time = elapsed(n, now)
        .map(format_duration)
        .unwrap_or_else(|| "-".into());
    let model = n.model.clone().unwrap_or_else(|| "알 수 없음".into());

    let mut lines = Vec::new();
    match n.kind {
        NodeKind::Session => {
            lines.push(field("제목", &dash(&n.title)));
            if let Some(p) = &n.project {
                lines.push(field("폴더", &ellipsize_start(p, value_w)));
            }
            lines.push(field("모델", &model));
            if n.model_history.len() > 1 {
                let hist: Vec<&str> = n.model_history.iter().map(|m| versioned_model(m)).collect();
                lines.push(field("이력", &ellipsize_start(&hist.join(" → "), value_w)));
            }
        }
        NodeKind::Subagent => {
            lines.push(field("설명", &dash(&n.description)));
            lines.push(field("역할", &dash(&n.agent_type)));
            lines.push(field("모델", &model));
        }
    }
    lines.push(field("상태", &status));
    lines.push(field("시간", &time));
    if let Some(c) = &n.cost {
        lines.push(field("비용", &format_cost(c)));
    }
    for url in n.prs.iter().rev().take(PR_ROWS) {
        lines.push(field("PR", &ellipsize_start(url, value_w)));
    }

    // 하위 서브에이전트까지 더한 값은 자식이 있을 때만 옆 칸에 둔다
    let own = n.tokens;
    let all = total_tokens(n);
    if all != TokenUsage::default() {
        let with_total = !n.children.is_empty();
        let columns = |own: String, all: String| {
            if with_total {
                vec![own, all]
            } else {
                vec![own]
            }
        };
        lines.push(Line::raw(""));
        let titles = if with_total {
            vec!["자신".to_owned(), "합계".to_owned()]
        } else {
            Vec::new()
        };
        lines.push(row(Span::styled("토큰", head), "", &titles, dim));
        for (label, own, all) in [
            ("입력", own.input, all.input),
            ("출력", own.output, all.output),
            ("캐시 읽기", own.cache_read, all.cache_read),
            ("캐시 쓰기", own.cache_creation, all.cache_creation),
        ] {
            let numbers = columns(format_tokens(own), format_tokens(all));
            let label = Span::styled(format!("  {label}"), dim);
            lines.push(row(label, "", &numbers, Style::new()));
        }
        if let Some(size) = n.context {
            // 노드마다 따로인 값이라 합계 칸은 비운다
            let label = Span::styled("  컨텍스트", dim);
            let numbers = columns(format_tokens(size), String::new());
            lines.push(row(label, "", &numbers, Style::new()));
        }
    }
    for s in activity_sections(&n.activity) {
        lines.push(Line::raw(""));
        let label = Span::styled(s.label, head);
        lines.push(row(label, "", &[s.total.to_string()], dim));
        for r in s.rows {
            let name = Span::raw(format!("  {}", r.name));
            lines.push(row(name, &r.bad, &[r.count.to_string()], Style::new()));
        }
    }
    lines
}

fn pad_left(text: &str, width: usize) -> String {
    format!("{}{text}", " ".repeat(width.saturating_sub(text.width())))
}

/// 폭을 넘으면 앞을 잘라 `…`를 붙인다. 경로처럼 끝이 중요한 글에 쓴다.
fn ellipsize_start(text: &str, width: usize) -> String {
    let text = plain(text);
    if text.width() <= width {
        return text;
    }
    let mut used = 1; // …
    let tail: Vec<char> = text
        .chars()
        .rev()
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect();
    std::iter::once('…').chain(tail.into_iter().rev()).collect()
}

/// 높이가 모자라면 묶음 사이의 빈 줄부터 뺀다.
fn squeeze(mut lines: Vec<Line<'static>>, height: usize) -> Vec<Line<'static>> {
    if lines.len() > height {
        lines.retain(|l| l.width() > 0);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Key;
    use agentree_core::{Cost, Snapshot};
    use chrono::{Duration, TimeZone};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
    }

    fn sub(id: &str, model: &str, status: Status) -> Node {
        let mut n = Node::new(id, NodeKind::Subagent);
        n.model = Some(model.into());
        n.agent_type = Some("web-fetch".into());
        n.description = Some("문서 조회".into());
        n.status = status;
        n.started_at = Some(t0());
        n.last_active_at = Some(t0() + Duration::seconds(103));
        n
    }

    fn sample(warnings: usize) -> App {
        let mut s = Node::new("s1", NodeKind::Session);
        s.model = Some("claude-sonnet-5-5".into());
        s.model_history = vec!["claude-opus-5-5".into(), "claude-sonnet-5-5".into()];
        s.title = Some("설계 회의".into());
        s.status = Status::Running;
        s.started_at = Some(t0());
        let mut a1 = sub("a1", "claude-haiku-5-5", Status::Done);
        a1.children
            .push(sub("a2", "claude-haiku-5-5", Status::Running));
        s.children.push(a1);
        App::new(
            "C:\\proj",
            Snapshot {
                sessions: vec![s],
                warnings,
            },
            false,
        )
    }

    /// 화면을 줄 단위 문자열로. 한글은 폭 2칸이라 뒤 칸이 공백으로 채워지므로,
    /// 한글 비교는 squash(공백 제거)로 한다.
    fn draw(app: &App, w: u16, h: u16) -> Vec<String> {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| render(f, app, t0() + Duration::seconds(120), Instant::now()))
            .unwrap();
        let buf = term.backend().buffer().clone();
        (0..h)
            .map(|y| {
                (0..w)
                    .map(|x| {
                        buf.cell((x, y))
                            .map(ratatui::buffer::Cell::symbol)
                            .unwrap_or("")
                    })
                    .collect()
            })
            .collect()
    }

    fn squash(lines: &[String]) -> String {
        lines.concat().replace(' ', "")
    }

    fn entry(kind: EntryKind, label: &str, text: &str, error: bool) -> Entry {
        Entry {
            at: None,
            kind,
            label: label.into(),
            text: text.into(),
            error,
            truncated: false,
        }
    }

    #[test]
    fn tokens_show_own_and_subtree_totals() {
        let mut s = Node::new("s", NodeKind::Session);
        let texts = |n: &Node| -> Vec<String> {
            detail_lines(n, Utc::now(), 40)
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        // 쓴 것이 없으면 줄이 없다
        assert!(!texts(&s).iter().any(|l| l.starts_with("토큰")));
        s.tokens.output = 1_500;
        let mut a = Node::new("a", NodeKind::Subagent);
        a.tokens.output = 500;
        s.children.push(a);
        let lines = texts(&s);
        let find = |label: &str| lines.iter().find(|l| l.starts_with(label)).unwrap();
        // 자신과 합계가 오른쪽에 맞춰 나란히 나온다
        assert!(find("토큰").ends_with("     자신     합계"));
        assert!(find("  출력").ends_with("     1.5k     2.0k"));
        assert!(!texts(&s.children[0]).concat().contains("합계"));
        assert!(!lines.concat().contains("컨텍스트"));
        s.context = Some(312_400);
        let with_context = texts(&s);
        let line = with_context.iter().find(|l| l.starts_with("  컨텍스트"));
        // 합계 칸은 비어 있다
        assert!(line.unwrap().ends_with("   312.4k         "));
        s.context = None;

        // 값이 아무리 길어도 줄 수는 그대로고 폭을 넘지 않는다
        let count = lines.len();
        s.title = Some("아주 긴 제목 ".repeat(20));
        s.project = Some(format!("C:\\{}\\api", "deep\\".repeat(30)));
        s.tokens.output = 123_456_789;
        s.activity.tools.insert("mcp_".repeat(30), 1_234_567);
        let long = detail_lines(&s, Utc::now(), 40);
        // 폴더 한 줄, 도구 묶음 세 줄(빈 줄 포함)
        assert_eq!(long.len(), count + 4);
        assert!(long.iter().all(|l| l.width() <= 40));
        assert!(long[1].to_string().ends_with("\\api"));
        assert_eq!(squeeze(long, 5).len(), count + 4 - 2);

        // 요약은 좁아도 잘리지 않게 줄을 나눈다
        let summary: Vec<String> = summary_lines(&session_stats(&s, Utc::now()), 20)
            .iter()
            .skip(3)
            .map(ToString::to_string)
            .collect();
        assert!(summary.len() > 1);
        assert!(summary.concat().contains("캐시 쓰기 0"));
    }

    #[test]
    fn enter_opens_conversation_screen_and_esc_closes() {
        let mut app = sample(0);
        app.handle_key(Key::Open);
        assert_eq!(app.open_request.take().as_deref(), Some("s1"));
        let mut es = vec![
            entry(EntryKind::User, "", "파일 찾아줘", false),
            entry(EntryKind::Assistant, "", "찾아볼게요.", false),
            entry(EntryKind::ToolCall, "Bash", "ls -la", false),
            entry(EntryKind::ToolResult, "Bash", "권한 없음", true),
            entry(EntryKind::Hook, "PreToolUse:Bash", "실패: exit 127", true),
            entry(EntryKind::Interrupt, "", "사용자가 중단함", false),
        ];
        for i in 0..30 {
            es.push(entry(
                EntryKind::ToolResult,
                "Bash",
                &format!("줄{i}"),
                false,
            ));
        }
        app.show_conversation("설계 회의".into(), Ok(es));
        let screen = draw(&app, 60, 12);
        let all = squash(&screen);
        assert!(all.contains("대화·설계회의"), "{screen:#?}");
        assert!(all.contains("▶지시"));
        assert!(all.contains("⚙Bashls-la"));
        assert!(all.contains("⚠훅PreToolUse:Bash실패:exit127"));
        assert!(all.contains("Esc닫기"));
        assert!(!all.contains("상세"));

        // End는 마지막 화면으로, 범위를 넘지 않게 고쳐진다
        app.handle_key(Key::End);
        let screen = draw(&app, 60, 12);
        assert!(squash(&screen).contains("줄29"), "{screen:#?}");
        let top = app.conversation.as_ref().unwrap().scroll.get();
        app.handle_key(Key::Up);
        assert_eq!(app.conversation.as_ref().unwrap().scroll.get(), top - 1);

        app.handle_key(Key::Quit);
        assert!(app.conversation.is_none());
        assert!(!app.quit);
    }

    fn many(range: std::ops::Range<usize>) -> Vec<Entry> {
        range
            .map(|i| entry(EntryKind::User, "", &format!("내용 {i}"), false))
            .collect()
    }

    #[test]
    fn all_projects_show_the_folder_of_each_session() {
        let mut app = sample(0);
        app.handle_key(Key::ToggleProjects);
        assert!(app.projects_request);
        assert_eq!(app.selected_project(), "C:\\proj");
        let mut snap = app.snapshot.clone();
        snap.sessions[0].project = Some("C:\\work\\api".into());
        app.switch(true, snap);
        assert_eq!(app.selected_project(), "C:\\work\\api");
        let s = squash(&draw(&app, 110, 14));
        assert!(s.contains("켜져있는모든프로젝트"), "{s}");
        assert!(s.contains("api·설계회의"), "{s}");
        assert!(s.contains("폴더C:\\work\\api"), "{s}");

        app.switch(true, Snapshot::default());
        assert!(squash(&draw(&app, 110, 14)).contains("켜져있는ClaudeCode가없습니다"));
    }

    #[test]
    fn open_conversation_follows_new_entries_only_at_the_end() {
        use agentree_core::conversation::Change;
        let mut app = sample(0);
        app.show_conversation("x".into(), Ok(many(0..20)));
        draw(&app, 60, 12);
        app.update_conversation(Change::Appended(many(20..21)));
        draw(&app, 60, 12);
        assert_eq!(app.conversation.as_ref().unwrap().scroll.get(), 0);

        app.handle_key(Key::End);
        draw(&app, 60, 12);
        app.update_conversation(Change::Appended(many(21..22)));
        assert!(squash(&draw(&app, 60, 12)).contains("내용21"));

        app.update_conversation(Change::Reset(many(90..91)));
        let s = squash(&draw(&app, 60, 12));
        assert!(s.contains("내용90") && !s.contains("내용21"));
    }

    #[test]
    fn search_jumps_between_matches_and_esc_clears_first() {
        let mut app = sample(0);
        app.show_conversation("x".into(), Ok(many(0..40)));
        draw(&app, 70, 12);
        app.handle_key(Key::Search);
        assert!(app.typing());
        for c in "용 3".chars() {
            app.handle_key(Key::Char(c));
        }
        // 3, 30~39
        let s = squash(&draw(&app, 70, 12));
        assert!(s.contains("찾기:용3▏1/11"), "{s}");
        app.handle_key(Key::Open);
        assert!(!app.typing());
        app.handle_key(Key::ToggleNotify);
        let s = squash(&draw(&app, 70, 12));
        assert!(s.contains("2/11") && s.contains("내용30"), "{s}");
        assert!(!app.notify);
        app.handle_key(Key::SearchPrev);
        app.handle_key(Key::SearchPrev);
        draw(&app, 70, 12);
        app.handle_key(Key::SearchPrev);
        let s = squash(&draw(&app, 70, 12));
        assert!(s.contains("11/11") && s.contains("내용39"), "{s}");

        app.handle_key(Key::Quit);
        assert!(app.conversation.as_ref().unwrap().search.query.is_empty());
        app.handle_key(Key::Quit);
        assert!(app.conversation.is_none());
    }

    #[test]
    fn conversation_error_and_ctrl_c() {
        let mut app = sample(0);
        app.show_conversation("x".into(), Err("기록 파일을 찾지 못했습니다.".into()));
        assert!(squash(&draw(&app, 60, 8)).contains("기록파일을찾지못했습니다."));
        app.handle_key(Key::ForceQuit);
        assert!(app.quit);
    }

    #[test]
    fn long_results_are_cut_to_a_few_lines() {
        let text = (0..20).map(|i| format!("r{i}")).collect::<Vec<_>>().join(
            "
",
        );
        let lines = conversation_lines(&[entry(EntryKind::ToolResult, "Bash", &text, false)], 40);
        assert_eq!(lines.len(), RESULT_LINES + 1);
        assert!(lines.last().unwrap().line.to_string().contains("잘림"));
        assert_eq!(wrap("가나다", 4), vec!["가나", "다"]);
    }

    #[test]
    fn shows_header_tree_and_session_details() {
        let app = sample(0);
        let screen = draw(&app, 80, 12);
        let all = squash(&screen);
        assert!(all.contains("Agentree"), "{screen:#?}");
        assert!(all.contains("C:\\proj"));
        assert!(all.contains("●[sonnet]설계회의"));
        assert!(all.contains("└─✓[haiku]web-fetch—문서조회"), "{screen:#?}");
        assert!(all.contains("└─●[haiku]"));
        // 세션이 선택되어 있으므로 세션 상세
        assert!(all.contains("제목설계회의"));
        assert!(all.contains("이력opus-5-5→sonnet-5-5"));
        assert!(all.contains("상태실행중"));
        assert!(all.contains("↑↓이동"));
        assert!(!all.contains("경고"));
    }

    #[test]
    fn v_cycles_all_views_in_title() {
        let mut app = sample(0);
        assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·트리"));
        app.handle_key(Key::CycleView);
        assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·나무"));
        app.handle_key(Key::CycleView);
        assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·타임라인"));
        app.handle_key(Key::CycleView);
        assert!(squash(&draw(&app, 80, 12)).contains("세션·전체·요약"));
        app.handle_key(Key::CycleView);
        assert_eq!(app.view, View::Tree);
        assert!(squash(&draw(&app, 80, 12)).contains("v보기"));
    }

    #[test]
    fn timeline_draws_bars_and_session_span() {
        let mut app = sample(0);
        app.view = View::Timeline;
        let screen = draw(&app, 100, 12);
        let all = squash(&screen);
        // 범위는 서브에이전트 시작(t0) ~ 실행 중인 a2의 지금(t0+2m)
        assert!(all.contains("·2m00s"), "{screen:#?}");
        // 서브에이전트는 설명 하나로 줄인 이름 + 막대
        assert!(all.contains("✓[haiku]문서조회"), "{screen:#?}");
        let bars = screen.iter().filter(|l| l.contains('█')).count();
        assert_eq!(bars, 2, "{screen:#?}");
    }

    #[test]
    fn summary_shows_stats_of_selected_session_above_tree() {
        let mut app = sample(0);
        app.view = View::Summary;
        app.handle_key(Key::Down); // 서브에이전트를 골라도 그 세션의 통계
        let screen = draw(&app, 80, 14);
        let all = squash(&screen);
        assert!(all.contains("에이전트2·동시최대2·깊이2"), "{screen:#?}");
        assert!(all.contains("haiku██"), "{screen:#?}");
        assert!(all.contains("●1✓1"), "{screen:#?}");
        assert!(all.contains("└─●[haiku]"));
    }

    /// 세션 아래에 자식 셋, 가운데 자식 아래에 하나.
    fn family() -> App {
        let mut app = sample(0);
        let s = &mut app.snapshot.sessions[0];
        s.children[0].children.clear();
        s.children.push(sub("b", "claude-opus-5-5", Status::Done));
        s.children.push(sub("c", "claude-opus-5-5", Status::Done));
        s.children[1]
            .children
            .push(sub("d", "claude-haiku-5-5", Status::Running));
        app.view = View::TopDown;
        app
    }

    #[test]
    fn topdown_draws_boxes_joined_to_their_parent() {
        let screen = draw(&family(), 100, 20);
        // 왼쪽 테두리 뒤부터 나무 창의 글자만 본다
        let pane: Vec<String> = screen[2..16]
            .iter()
            .map(|l| l.chars().skip(1).take(45).collect::<String>())
            .map(|l| l.trim_end().to_owned())
            .collect();
        let want = [
            "               ┌───────────┐",
            "               │ ● sonnet  │",
            "               │ 설 계  회 의  │",
            "               └─────┬─────┘",
            "      ┌──────────────┼──────────────┐",
        ];
        assert_eq!(pane[..5], want, "{pane:#?}");
        assert_eq!(pane[5].matches('┴').count(), 3, "{pane:#?}");
        assert_eq!(pane[8].matches('┬').count(), 1, "{pane:#?}");
        assert_eq!(pane[9].trim(), "│", "{pane:#?}");
        assert!(
            squash(&pane[11..13]).contains("●haiku││문서조회"),
            "{pane:#?}"
        );
    }

    #[test]
    fn topdown_scrolls_to_the_selected_box() {
        let mut app = family();
        app.handle_key(Key::Down);
        // 창이 상자 하나 남짓이라 옮길 때마다 스크롤해야 한다
        for id in ["a1", "b", "c"] {
            assert_eq!(app.selected_node().unwrap().id, id);
            assert_eq!(reversed_rows(&app, 40, 9).len(), 4, "{id}");
            let screen = draw(&app, 40, 9);
            assert!(squash(&screen).contains("문서조회"), "{screen:#?}");
            app.handle_key(Key::Right);
        }
        app.handle_key(Key::Up);
        assert_eq!(reversed_rows(&app, 40, 9), [2, 3, 4, 5]);
    }

    #[test]
    fn topdown_folds_and_shortens() {
        let mut app = family();
        app.snapshot.sessions[0].title =
            Some("아주 긴 제목이라서\n상자에 다 들어가지 않는다".into());
        app.handle_key(Key::Fold);
        let all = squash(&draw(&app, 100, 12));
        assert!(all.contains("●sonnet▸4"), "{all}");
        assert!(all.contains("아주긴제목이라서…"), "{all}");
        assert!(!all.contains("✓opus"), "{all}");
        assert!(all.contains("Space접기"), "{all}");
    }

    #[test]
    fn topdown_survives_any_window_size() {
        let mut app = family();
        for _ in 0..2 {
            app.handle_key(Key::Down);
            for w in 0..60 {
                for h in 0..14 {
                    draw(&app, w, h);
                }
            }
        }
    }

    #[test]
    fn wide_letters_cut_by_the_edge_become_blank() {
        let mut src = Buffer::empty(Rect::new(0, 0, 4, 1));
        src.set_string(0, 0, "가나", Style::new());
        let area = Rect::new(0, 0, 3, 1);
        let mut dst = Buffer::empty(area);
        blit(&src, &mut dst, area, 0, 0);
        assert_eq!(dst[(0, 0)].symbol(), "가");
        assert_eq!(dst[(2, 0)].symbol(), " ");
        blit(&src, &mut dst, area, -1, 0);
        assert_eq!(dst[(0, 0)].symbol(), " ");
        assert_eq!(dst[(1, 0)].symbol(), "나");
    }

    #[test]
    fn selecting_subagent_shows_role_and_duration() {
        let mut app = sample(0);
        app.handle_key(Key::Down);
        let all = squash(&draw(&app, 80, 12));
        assert!(all.contains("모델claude-haiku-5-5"));
        assert!(all.contains("역할web-fetch"));
        assert!(all.contains("설명문서조회"));
        assert!(all.contains("상태완료"));
        assert!(all.contains("시간1m43s"));
    }

    #[test]
    fn detail_shows_cost_and_recent_prs() {
        let mut s = Node::new("s", NodeKind::Session);
        s.cost = Some(Cost {
            usd: 11.857,
            partial: true,
        });
        s.prs = (1..=4).map(|i| format!("https://x/pull/{i}")).collect();
        let lines: Vec<String> = detail_lines(&s, Utc::now(), 40)
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(lines.contains(&"비용  $11.86 이상".to_owned()));
        let prs: Vec<&String> = lines.iter().filter(|l| l.starts_with("PR")).collect();
        assert_eq!(
            prs,
            [
                "PR    https://x/pull/4",
                "PR    https://x/pull/3",
                "PR    https://x/pull/2"
            ]
        );
    }

    #[test]
    fn detail_shows_activity_lines() {
        let mut app = sample(0);
        if let Some(a1) = app.snapshot.sessions[0].children.first_mut() {
            a1.activity.tools.insert("Bash".into(), 3);
            a1.activity
                .mcp
                .entry("figma".into())
                .or_default()
                .insert("get".into(), 1);
        }
        app.handle_key(Key::Down);
        let screen = draw(&app, 100, 18);
        let all = squash(&screen);
        assert!(all.contains("Bash3"), "{screen:#?}");
        assert!(all.contains("figma·get1"), "{screen:#?}");
        assert!(!all.contains("스킬"));
    }

    #[test]
    fn collapsed_node_shows_hidden_count() {
        let mut app = sample(0);
        app.handle_key(Key::Down);
        app.handle_key(Key::Left);
        let all = squash(&draw(&app, 80, 12));
        assert!(all.contains("✓[haiku]▸1"));
        assert!(!all.contains("●[haiku]"));
    }

    #[test]
    fn collapsed_marker_comes_before_session_title() {
        let mut app = sample(0);
        app.handle_key(Key::Left); // 세션 s1 접기 (하위 2개)
        let all = squash(&draw(&app, 80, 12));
        assert!(all.contains("[sonnet]▸2설계회의"), "{all}");
    }

    #[test]
    fn footer_shows_update_notice_next_to_warnings() {
        use crate::update::Release;
        let mut app = sample(2);
        let rel = Release {
            version: "0.4.0".into(),
            url: String::new(),
            signature: String::new(),
        };
        app.update = UpdateState::Available(rel.clone());
        let screen = draw(&app, 120, 20);
        let last = squash(&screen[screen.len() - 1..]);
        assert!(last.contains("새버전v0.4.0·u업데이트"), "{last}");
        assert!(last.contains("경고2"), "{last}");

        app.update = UpdateState::Failed(rel, "가".repeat(60));
        let now = Instant::now();
        let notice = update_notice(&app.update, now).unwrap();
        assert!(
            notice.contains(&format!("{}…", "가".repeat(40))),
            "{notice}"
        );
        assert_eq!(update_notice(&UpdateState::Idle, now), None);

        // 최신이라는 결과는 잠깐만 보여준다
        let up = UpdateState::UpToDate(now);
        assert!(update_notice(&up, now).unwrap().contains("최신 버전입니다"));
        assert_eq!(update_notice(&up, now + UPDATE_RESULT_FOR), None);
        let failed = update_notice(&UpdateState::CheckFailed("오프라인".into()), now).unwrap();
        assert!(failed.contains("c 다시 확인"), "{failed}");
    }

    #[test]
    fn warning_count_is_not_clipped_on_narrow_screen() {
        let app = sample(7);
        let all = squash(&draw(&app, 40, 12));
        assert!(all.contains("경고7"), "{all}");
    }

    #[test]
    fn empty_and_warning_states() {
        let app = App::new(
            "C:\\proj",
            Snapshot {
                sessions: vec![],
                warnings: 3,
            },
            false,
        );
        let all = squash(&draw(&app, 80, 12));
        let head: String = EMPTY_MESSAGE.replace(' ', "").chars().take(6).collect();
        assert!(all.contains(&head));
        assert!(all.contains("경고3"));
    }

    #[test]
    fn selected_row_scrolls_into_view() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.status = Status::Ended;
        for i in 0..30 {
            s.children
                .push(sub(&format!("a{i:02}"), "claude-opus-5-5", Status::Done));
        }
        let mut app = App::new(
            "p",
            Snapshot {
                sessions: vec![s],
                warnings: 0,
            },
            false,
        );
        for _ in 0..30 {
            app.handle_key(Key::Down);
        }
        // 마지막 자식(a29)이 선택됨 → 상세 패널과 함께 마지막 행이 화면에 보여야 한다
        let screen = draw(&app, 80, 10);
        assert!(
            screen.iter().any(|l| l.contains("└─ ✓ [opus]")),
            "{screen:#?}"
        );
    }

    /// 선택(REVERSED)된 셀이 있는 줄 번호들.
    fn reversed_rows(app: &App, w: u16, h: u16) -> Vec<u16> {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| render(f, app, t0() + Duration::seconds(120), Instant::now()))
            .unwrap();
        let buf = term.backend().buffer().clone();
        (0..h)
            .filter(|&y| {
                (0..w).any(|x| {
                    buf.cell((x, y))
                        .is_some_and(|c| c.modifier.contains(Modifier::REVERSED))
                })
            })
            .collect()
    }

    #[test]
    fn moving_up_after_scrolling_moves_highlight_not_list() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.status = Status::Ended;
        for i in 0..30 {
            s.children
                .push(sub(&format!("a{i:02}"), "claude-opus-5-5", Status::Done));
        }
        let mut app = App::new(
            "p",
            Snapshot {
                sessions: vec![s],
                warnings: 0,
            },
            false,
        );
        for _ in 0..30 {
            app.handle_key(Key::Down);
        }
        let (w, h) = (80, 10);
        let last_line = h - 3; // 헤더 1 + 테두리 1 위, 푸터 1 + 테두리 1 아래 → 트리 마지막 줄
        let before = reversed_rows(&app, w, h);
        assert_eq!(before, [last_line], "바닥에 선택");
        app.handle_key(Key::Up);
        let after = reversed_rows(&app, w, h);
        assert_eq!(after.len(), 1);
        assert_ne!(after, [last_line], "{after:?}");
    }

    #[test]
    fn selected_and_flashing_node_shows_both_highlights() {
        let mut app = sample(0);
        app.apply(
            &agentree_core::Event::NodeAdded {
                parent: Some("s1".into()),
                node: sub("new", "claude-opus-5-5", Status::Running),
            },
            Instant::now(),
        );
        for _ in 0..3 {
            app.handle_key(Key::Down); // s1 -> a1 -> a2 -> new
        }
        assert_eq!(app.selected_node().unwrap().id, "new");
        let mut term = Terminal::new(TestBackend::new(80, 12)).unwrap();
        term.draw(|f| render(f, &app, t0(), Instant::now()))
            .unwrap();
        let buf = term.backend().buffer().clone();
        let cell = (0..80)
            .filter_map(|x| buf.cell((x, 5)))
            .find(|c| c.symbol() == "o")
            .expect("선택 줄의 [opus] 글자");
        assert!(cell.modifier.contains(Modifier::REVERSED), "{cell:?}");
        assert!(cell.modifier.contains(Modifier::BOLD), "{cell:?}");
    }

    #[test]
    fn title_shows_mode_and_help_mentions_toggle() {
        let mut app = App::new("p", sample(0).snapshot, true);
        let all = squash(&draw(&app, 100, 12));
        assert!(all.contains("세션·활성만"), "{all}");
        assert!(all.contains("a전체/활성"));
        app.handle_key(Key::ToggleActive);
        let all = squash(&draw(&app, 100, 12));
        assert!(all.contains("세션·전체"));
    }

    #[test]
    fn active_mode_with_nothing_running_explains_how_to_see_all() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.status = Status::Ended;
        let app = App::new(
            "p",
            Snapshot {
                sessions: vec![s],
                warnings: 0,
            },
            true,
        );
        let all = squash(&draw(&app, 100, 12));
        let head: String = ACTIVE_EMPTY_MESSAGE
            .replace(' ', "")
            .chars()
            .take(8)
            .collect();
        assert!(all.contains(&head), "{all}");
    }

    #[test]
    fn model_colors_by_family() {
        assert_eq!(model_color("opus"), Color::Magenta);
        assert_eq!(model_color("sonnet"), Color::Cyan);
        assert_eq!(model_color("haiku"), Color::Green);
        assert_eq!(model_color("fable"), Color::Yellow);
        assert_eq!(model_color("?"), Color::Gray);
    }
}
