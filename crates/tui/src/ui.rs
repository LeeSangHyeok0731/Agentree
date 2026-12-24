//! 화면 그리기. 여기서는 창을 나누고 위아래 줄을 그리며, 각 창은 하위 모듈이 그린다.

mod boxes;
mod conversation;
mod detail;
mod style;
#[cfg(test)]
mod tests;
mod text;
mod tree;

use std::time::Instant;

use agentree_core::{Node, NodeKind};
use chrono::{DateTime, Utc};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use self::conversation::{conversation_help, render_conversation};
use self::detail::render_detail;
use self::tree::render_tree;
use crate::app::{App, UpdateState, View};

const KEYS_HELP: &str = " ↑↓ 이동  ←→ 접기/펼치기  Enter 대화  a 전체/활성  v 보기  p 프로젝트  n 알림  c 업데이트  q 종료";

const TOPDOWN_HELP: &str = " ↑↓ 부모/자식  ←→ 옆  Space 접기  Enter 대화  a 전체/활성  v 보기  p 프로젝트  n 알림  c 업데이트  q 종료";

/// "최신 버전입니다" 같은 확인 결과를 보여주는 시간.
const UPDATE_RESULT_FOR: std::time::Duration = std::time::Duration::from_secs(5);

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
    if app.caps_lock {
        let on = Line::styled("Caps Lock 켜짐 ", Style::new().fg(Color::Yellow));
        let [_, right] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(on.width() as u16)])
                .areas(header);
        frame.render_widget(on, right);
    }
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
        UpdateState::InApp(v) => format!("새 버전 v{v} · 데스크톱 앱에서 업데이트하세요 "),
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
