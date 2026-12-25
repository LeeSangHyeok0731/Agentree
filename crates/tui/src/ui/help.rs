//! 단축키를 모아 보여주는 도움말 화면.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use unicode_width::UnicodeWidthStr;

use super::text::wrap;
use crate::app::App;

/// 아래 줄에는 도움말을 여는 키만 둔다.
pub(super) const HELP_HINT: &str = " ? 도움말";
pub(super) const HELP_CLOSE: &str = " q / Esc 닫기";

/// 키 칸의 폭.
const KEY_W: usize = 15;

type Section = (&'static str, &'static [(&'static str, &'static str)]);

const SECTIONS: &[Section] = &[
    (
        "세션 목록",
        &[
            ("↑ ↓ (k j)", "위아래로 이동합니다."),
            ("← → (h l)", "서브에이전트를 접거나 펼칩니다."),
            ("Enter", "선택한 세션이나 서브에이전트의 대화를 봅니다."),
            ("a", "실행 중인 것만 볼지 모두 볼지 바꿉니다."),
            ("v", "트리, 나무, 타임라인, 요약 순서로 보기를 바꿉니다."),
            ("p", "이 폴더만 볼지 켜져 있는 모든 폴더를 볼지 바꿉니다."),
            ("r", "상세 패널의 PR 목록을 펼치거나 접습니다."),
            (
                "n",
                "세션이 입력을 기다리면 알려 주는 알림을 켜거나 끕니다.",
            ),
            ("c", "업데이트된 버전이 있는지 확인합니다."),
            ("u", "새 버전 알림이 떴을 때 업데이트합니다."),
            ("q / Esc", "Agentree를 종료합니다."),
        ],
    ),
    (
        "나무 보기",
        &[
            ("↑ ↓ (k j)", "부모나 자식으로 이동합니다."),
            ("← → (h l)", "옆 상자로 이동합니다."),
            ("Space", "선택한 상자의 서브에이전트를 접거나 펼칩니다."),
        ],
    ),
    (
        "대화 보기",
        &[
            ("↑ ↓ PgUp PgDn", "위아래로 스크롤합니다."),
            ("Home End", "처음이나 끝으로 이동합니다."),
            ("/", "대화에서 글자를 찾습니다."),
            ("n / Enter", "다음으로 찾은 곳으로 이동합니다."),
            ("Shift+n", "이전으로 찾은 곳으로 이동합니다."),
            (
                "q / Esc",
                "찾는 중이면 찾기를 지우고, 아니면 대화를 닫습니다.",
            ),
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
        lines.push(Line::styled(format!(" {title}"), bold));
        for (key, text) in *keys {
            for (i, part) in wrap(text, text_w).into_iter().enumerate() {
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
    let mut block = Block::bordered().title(" 도움말 ");
    if max > 0 {
        let pos = format!(" {}/{} ", top + height, lines.len());
        block = block.title_bottom(Line::from(pos).right_aligned());
    }
    let shown: Vec<Line> = lines.into_iter().skip(top).take(height).collect();
    frame.render_widget(Paragraph::new(shown).block(block), area);
}
