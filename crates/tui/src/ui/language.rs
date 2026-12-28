//! 화면 언어를 고르는 목록.

use agentree_core::i18n::{self, Lang};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};

use crate::app::{App, scroll_offset};

/// 언어 이름은 지금 언어를 못 읽어도 알아보도록 각 언어로 적는다.
pub(super) fn render_language(frame: &mut Frame, app: &App, area: Rect) {
    let Some(selected) = app.language_menu else {
        return;
    };
    let block = Block::bordered().title(format!(" {} ", i18n::text("lang.title")));
    let height = usize::from(block.inner(area).height);
    let lines: Vec<Line> = Lang::ALL
        .iter()
        .enumerate()
        .skip(scroll_offset(0, selected, Lang::ALL.len(), height))
        .take(height)
        .map(|(i, lang)| {
            let mark = if *lang == i18n::current() { "✓" } else { " " };
            let style = if i == selected {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                Style::new()
            };
            Line::styled(format!(" {mark} {} ", lang.name()), style)
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).block(block), area);
}
