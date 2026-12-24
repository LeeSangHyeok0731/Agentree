//! 단축키를 모아 보여주는 도움말 화면.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use unicode_width::UnicodeWidthStr;

use crate::app::App;

/// 아래 줄에는 도움말을 여는 키만 둔다.
pub(super) const HELP_HINT: &str = " ? 도움말";
pub(super) const HELP_CLOSE: &str = " Esc 닫기";

/// 키 칸의 폭.
const KEY_W: usize = 18;

type Section = (&'static str, &'static [(&'static str, &'static str)]);

const SECTIONS: &[Section] = &[
    (
        "세션 목록",
        &[
            ("↑ ↓ (k j)", "이동"),
            ("← → (h l)", "접기 / 펼치기"),
            ("Enter", "대화 보기"),
            ("a", "실행 중인 것만 / 전체"),
            ("v", "보기 바꾸기 (트리, 나무, 타임라인, 요약)"),
            ("p", "이 폴더 / 켜져 있는 모든 폴더"),
            ("n", "입력 대기 알림 켜기 / 끄기"),
            ("c", "지금 업데이트 확인"),
            ("u", "새 버전으로 업데이트 (알림이 떴을 때)"),
            ("q Esc", "종료"),
        ],
    ),
    (
        "나무 보기",
        &[
            ("↑ ↓ (k j)", "부모 / 자식"),
            ("← → (h l)", "옆으로 이동"),
            ("Space", "접기 / 펼치기"),
        ],
    ),
    (
        "대화 보기",
        &[
            ("↑ ↓ PgUp PgDn", "스크롤"),
            ("Home End", "처음 / 끝"),
            ("/", "찾기"),
            ("n Enter", "다음 찾기"),
            ("Shift+n", "이전 찾기"),
            ("Esc q", "찾기 지우기, 대화 닫기"),
        ],
    ),
];

pub(super) fn render_help(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines = Vec::new();
    for (title, keys) in SECTIONS {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let bold = Style::new().add_modifier(Modifier::BOLD);
        lines.push(Line::styled(format!(" {title}"), bold));
        for (key, text) in *keys {
            let pad = " ".repeat(KEY_W.saturating_sub(key.width()));
            lines.push(Line::from(vec![
                Span::styled(format!("   {key}{pad}"), Style::new().fg(Color::Yellow)),
                Span::raw(*text),
            ]));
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
