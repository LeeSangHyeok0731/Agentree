//! 상태, 모델, 선택에 따른 색.

use agentree_core::{Node, Status};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;

pub(super) fn highlight(line: Line<'static>, selected: bool, flashing: bool) -> Line<'static> {
    match highlight_style(selected, flashing) {
        Some(style) => line.style(style),
        None => line,
    }
}

pub(super) fn highlight_style(selected: bool, flashing: bool) -> Option<Style> {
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

pub(super) fn status_style(n: &Node) -> Style {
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
pub(super) fn model_color(short: &str) -> Color {
    match short {
        "opus" => Color::Magenta,
        "sonnet" => Color::Cyan,
        "haiku" => Color::Green,
        "fable" => Color::Yellow,
        _ => Color::Gray,
    }
}
