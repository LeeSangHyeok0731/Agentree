//! 단축키를 모아 보여주는 도움말 화면.

use agentree_core::i18n;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use unicode_width::UnicodeWidthStr;

use super::text::wrap_words;
use crate::app::App;

/// 키 칸의 폭.
const KEY_W: usize = 15;

/// 제목의 키와, 단축키·설명의 키.
type Section = (&'static str, &'static [(&'static str, &'static str)]);

pub(super) const SECTIONS: &[Section] = &[
    (
        "help.section_list",
        &[
            ("↑ ↓ (k j)", "help.move"),
            ("← → (h l)", "help.fold"),
            ("Enter", "help.open"),
            ("Tab", "help.detail"),
            ("a", "help.active"),
            ("v", "help.view"),
            ("p", "help.projects"),
            ("r", "help.prs"),
            ("n", "help.notify"),
            ("g", "help.language"),
            ("c", "help.check_update"),
            ("u", "help.update"),
            ("q / Esc", "help.quit"),
        ],
    ),
    (
        "help.section_topdown",
        &[
            ("↑ ↓ (k j)", "help.topdown_move"),
            ("← → (h l)", "help.topdown_beside"),
            ("Space", "help.topdown_fold"),
        ],
    ),
    (
        "help.section_conversation",
        &[
            ("↑ ↓ PgUp PgDn", "help.scroll"),
            ("Home End", "help.home_end"),
            ("/", "help.find"),
            ("n / Enter", "help.next_match"),
            ("Shift+n", "help.prev_match"),
            ("q / Esc", "help.conversation_close"),
        ],
    ),
];

pub(super) fn render_help(frame: &mut Frame, app: &App, area: Rect) {
    let text_w = (area.width as usize).saturating_sub(2 + 3 + KEY_W).max(2);
    let mut lines = Vec::new();
    for (title, keys) in SECTIONS {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let bold = Style::new().add_modifier(Modifier::BOLD);
        lines.push(Line::styled(format!(" {}", i18n::text(title)), bold));
        for (key, text) in *keys {
            for (i, part) in wrap_words(i18n::text(text), text_w).into_iter().enumerate() {
                let key = if i == 0 { *key } else { "" };
                let pad = " ".repeat(KEY_W.saturating_sub(key.width()));
                lines.push(Line::from(vec![
                    Span::styled(format!("   {key}{pad}"), Style::new().fg(Color::Yellow)),
                    Span::raw(part),
                ]));
            }
        }
    }
    let height = area.height.saturating_sub(2) as usize;
    let max = lines.len().saturating_sub(height);
    let top = app.help_scroll.get().min(max);
    app.help_scroll.set(top);
    let mut block = Block::bordered().title(format!(" {} ", i18n::text("help.title")));
    if max > 0 {
        let pos = format!(" {}/{} ", top + height, lines.len());
        block = block.title_bottom(Line::from(pos).right_aligned());
    }
    let shown: Vec<Line> = lines.into_iter().skip(top).take(height).collect();
    frame.render_widget(Paragraph::new(shown).block(block), area);
}
