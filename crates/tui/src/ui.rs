//! 화면 그리기. 여기서는 창을 나누고 위아래 줄을 그리며, 각 창은 하위 모듈이 그린다.

mod boxes;
mod conversation;
mod detail;
mod help;
mod language;
mod style;
#[cfg(test)]
mod tests;
mod text;
mod tree;

use std::time::Instant;

use agentree_core::i18n;
use agentree_core::{Node, NodeKind};
use chrono::{DateTime, Utc};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use unicode_width::UnicodeWidthStr;

use self::conversation::{conversation_help, render_conversation};
use self::detail::render_detail;
use self::help::render_help;
use self::language::render_language;
use self::text::ellipsize;
use self::tree::render_tree;
use crate::app::{App, UpdateState};

/// "최신 버전입니다" 같은 확인 결과를 보여주는 시간.
const UPDATE_RESULT_FOR: std::time::Duration = std::time::Duration::from_secs(5);

/// 상세를 트리 옆이 아니라 아래에 둘지. 좁고 긴 창(Claude Code 옆 패널 등)에서 둘 다 잘리지 않게 한다.
/// 80칸부터는 옆에 두어도 읽을 만하므로, 80x24 같은 보통 터미널보다 높을 때만 쌓는다.
fn stacked(body: Rect) -> bool {
    let min_height = match body.width {
        0..80 => 16,
        80..100 => 28,
        _ => return false,
    };
    body.height >= min_height
}

pub fn render(frame: &mut Frame, app: &App, now: DateTime<Utc>, instant: Instant) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let place = if app.all_projects {
        i18n::text("header.all_projects")
    } else {
        &app.project
    };
    frame.render_widget(
        Paragraph::new(format!(" Agentree · {place}"))
            .style(Style::new().add_modifier(Modifier::BOLD)),
        header,
    );
    // 찾기에서는 한글을 그대로 넣으므로 알리지 않는다
    let states: Vec<&str> = [
        (app.hangul && !app.typing(), "header.hangul"),
        (app.caps_lock, "header.caps_lock"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, key)| i18n::text(key))
    .collect();
    if !states.is_empty() {
        let on = Line::styled(
            format!(" {} ", states.join("  ")),
            Style::new().fg(Color::Yellow),
        );
        let [_, right] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(on.width() as u16)])
                .areas(header);
        frame.render_widget(on, right);
    }
    let dim = Style::new().fg(Color::DarkGray);
    if app.help {
        render_help(frame, app, body);
        frame.render_widget(
            Paragraph::new(format!(" {}", i18n::text("help.close"))).style(dim),
            footer,
        );
        return;
    }
    if app.language_menu.is_some() {
        render_language(frame, app, body);
        let keys = format!(" {}", i18n::text("lang.keys"));
        frame.render_widget(Paragraph::new(keys).style(dim), footer);
        return;
    }
    if let Some(c) = &app.conversation {
        render_conversation(frame, c, body);
        frame.render_widget(Paragraph::new(conversation_help(c)).style(dim), footer);
        return;
    }
    let [tree_area, detail_area] = if stacked(body) {
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(body)
    } else {
        Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(body)
    };
    render_tree(frame, app, now, instant, tree_area);
    render_detail(frame, app, now, detail_area);

    let hint = format!(" {} ", i18n::text("help.hint"));
    let room = usize::from(footer.width).saturating_sub(hint.width());
    let right = footer_notices(app, instant, room);
    let [help_area, right_area] =
        Layout::horizontal([Constraint::Min(0), Constraint::Length(right.width() as u16)])
            .areas(footer);
    frame.render_widget(Paragraph::new(hint).style(dim), help_area);
    frame.render_widget(Paragraph::new(right), right_area);
}

/// 새 버전 알림 옆에 둘 때 오류가 이보다 좁아지면 읽을 수 없으므로 알림 대신 오류만 보여준다.
const MIN_ERROR_W: usize = 30;

/// 아래 줄 오른쪽의 오류, 새 버전 알림, 경고 수. 폭이 모자라면 오류 내용부터 줄이고 그래도
/// 모자라면 알림을 빼서, 경고 수와 도움말 키가 밀려나지 않게 한다.
fn footer_notices(app: &App, instant: Instant, width: usize) -> Line<'static> {
    let warnings = match app.snapshot.warnings {
        0 => String::new(),
        n => format!("{} ", i18n::fill("footer.warnings", &[("n", &n)])),
    };
    let mut room = width.saturating_sub(warnings.width());
    let notice = |width| update_notice(&app.update, instant, width);
    let mut right = Vec::new();
    let mut show_notice = true;
    if let Some(e) = app.language_error.as_ref().or(app.error.as_ref()) {
        let e = ellipsize(&shorten(e), room.saturating_sub(1));
        // 알림은 업데이트 오류의 내용만 줄일 수 있다
        let [full, least] = [usize::MAX, 0].map(|w| notice(w).map_or(0, |n| n.width()));
        let shared = (room / 2).min(room.saturating_sub(least));
        let error_w = room.saturating_sub(full).max(shared).saturating_sub(1);
        show_notice = error_w >= e.width().min(MIN_ERROR_W);
        let error = if show_notice {
            ellipsize(&e, error_w)
        } else {
            e
        };
        room = room.saturating_sub(error.width() + 1);
        right.push(Span::styled(
            format!("{error} "),
            Style::new().fg(Color::Red),
        ));
    }
    if show_notice && let Some(n) = notice(room) {
        // 80칸보다 좁은 창에서는 줄일 수 없는 알림도 잘라야 한다
        let n = ellipsize(n.trim_end(), room.saturating_sub(1));
        right.push(Span::styled(
            format!("{n} "),
            Style::new().fg(Color::Yellow),
        ));
    }
    right.push(Span::styled(warnings, Style::new().fg(Color::DarkGray)));
    Line::from(right)
}

/// 업데이트 오류는 이 글자 수까지만 보여준다.
const UPDATE_ERROR_CHARS: usize = 40;

/// 아래 줄 오른쪽에 띄우는 새 버전 알림. 오류 내용은 전체가 `width`칸에 들도록 줄인다.
pub fn update_notice(state: &UpdateState, now: Instant, width: usize) -> Option<String> {
    let recent = |t: &Instant| now.saturating_duration_since(*t) < UPDATE_RESULT_FOR;
    let failed = |notice: &dyn Fn(&str) -> String, reason: &str| {
        let room = width.saturating_sub(notice("").width() + 1);
        notice(&ellipsize(&shorten(reason), room))
    };
    let notice = match state {
        UpdateState::Checking => i18n::text("update.checking").to_owned(),
        UpdateState::UpToDate(t) if recent(t) => {
            let version = format!("v{}", crate::update::CURRENT);
            i18n::fill("update.latest", &[("version", &version)])
        }
        UpdateState::Disabled(t) if recent(t) => i18n::text("update.unavailable").to_owned(),
        UpdateState::Idle | UpdateState::UpToDate(_) | UpdateState::Disabled(_) => return None,
        UpdateState::CheckFailed(e) => failed(
            &|reason| i18n::fill("update.check_failed_key", &[("reason", &reason)]),
            e,
        ),
        UpdateState::Available(r) => i18n::fill("update.available_key", &[("version", &r.version)]),
        UpdateState::Manual(v) => i18n::fill("update.manual", &[("version", v)]),
        UpdateState::InApp(v) => i18n::fill("update.in_app", &[("version", v)]),
        UpdateState::Installing(r) => i18n::fill("update.installing", &[("version", &r.version)]),
        UpdateState::Failed(_, e) => failed(
            &|reason| i18n::fill("update.failed_key", &[("reason", &reason)]),
            e,
        ),
    };
    Some(format!("{notice} "))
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
        NodeKind::Session => n
            .title
            .clone()
            .unwrap_or_else(|| i18n::text("node.session").into()),
        NodeKind::Subagent => match (&n.agent_type, &n.description) {
            (Some(t), Some(d)) => format!("{t} — {d}"),
            (Some(x), None) | (None, Some(x)) => x.clone(),
            (None, None) => i18n::text("node.subagent").into(),
        },
    }
}
