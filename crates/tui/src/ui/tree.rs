//! 왼쪽 창: 트리, 타임라인, 요약 보기. 나무 보기는 `boxes`가 그린다.

use std::time::Instant;

use agentree_core::NodeKind;
use agentree_core::display::{
    format_duration, project_name, short_model, status_symbol, token_line,
};
use agentree_core::i18n;
use agentree_core::stats::{SessionStats, bar_cells, interval, session_stats, time_range};
use chrono::{DateTime, Local, Utc};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use super::boxes::render_topdown;
use super::style::{highlight, model_color, status_style};
use super::text::{fit, wrap_words};
use crate::app::{App, Row, View, scroll_offset};

pub(super) fn render_tree(
    frame: &mut Frame,
    app: &App,
    now: DateTime<Utc>,
    instant: Instant,
    area: Rect,
) {
    let mode = if app.active_only {
        i18n::text("filter.active")
    } else {
        i18n::text("filter.all")
    };
    let bell = if app.notify {
        format!("· {} ", i18n::text("list.notify"))
    } else {
        String::new()
    };
    let title = format!(
        " {} · {mode} · {} {bell}",
        i18n::text("list.title"),
        app.view.label()
    );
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
            i18n::text("empty.all")
        } else if app.snapshot.sessions.is_empty() {
            i18n::text("empty.folder")
        } else {
            i18n::text("empty.active")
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

/// 요약 블록: 에이전트 수·동시 최대·깊이, 모델별 막대, 상태별 수.
pub(super) fn summary_lines(st: &SessionStats, width: usize) -> Vec<Line<'static>> {
    let dim = Style::new().fg(Color::DarkGray);
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{} ", i18n::text("summary.agents")), dim),
        Span::raw(st.agents.to_string()),
        Span::styled(format!(" · {} ", i18n::text("summary.max_concurrent")), dim),
        Span::raw(st.max_concurrent.to_string()),
        Span::styled(format!(" · {} ", i18n::text("summary.depth")), dim),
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
        models.push(Span::styled(i18n::text("summary.no_subagents"), dim));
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
        let text = format!("{} {v}", i18n::text("tokens.title"));
        for l in wrap_words(&text, width.max(1)) {
            lines.push(Line::styled(l, dim));
        }
    }
    lines
}
