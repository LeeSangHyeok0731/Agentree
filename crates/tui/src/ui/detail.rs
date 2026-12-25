//! 오른쪽 창: 선택한 노드의 상세 정보.

use agentree_core::display::{
    PR_ROWS, activity_sections, elapsed, format_cost, format_duration, format_tokens, pr_label,
    status_label, versioned_model,
};
use agentree_core::stats::total_tokens;
use agentree_core::{Node, NodeKind, TokenUsage};
use chrono::{DateTime, Utc};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use unicode_width::UnicodeWidthStr;

use super::text::{ellipsize, ellipsize_start, pad_left};
use crate::app::{App, PrTitles};

/// 상세 패널의 표를 이 폭까지만 넓힌다. 더 넓으면 이름과 숫자가 멀어져 읽기 어렵다.
const TABLE_W: usize = 44;

/// 숫자 칸의 폭 ("120.0k", "합계"와 앞 여백).
const NUM_W: usize = 9;

pub(super) fn render_detail(frame: &mut Frame, app: &App, now: DateTime<Utc>, area: Rect) {
    let block = Block::bordered().title(" 상세 ");
    match app.selected_node() {
        Some(n) => {
            let inner = block.inner(area);
            let (lines, pr_rows) =
                detail_lines(n, app.prs_open(n), &app.pr_titles, now, inner.width.into());
            // PR 위로는 빈 줄이 없어서 squeeze를 거쳐도 줄 번호가 그대로다
            let rows = inner.rows().enumerate();
            app.links.borrow_mut().extend(rows.filter_map(|(i, area)| {
                let (_, url) = pr_rows.iter().find(|(line, _)| *line == i)?;
                Some((area, url.clone()))
            }));
            let text = Paragraph::new(squeeze(lines, inner.height.into()));
            frame.render_widget(text.block(block), area);
        }
        None => frame.render_widget(block, area),
    }
}

/// 상세 패널 내용. 항목마다 한 줄이고 줄을 나누지 않아서, 값이 길어져도 아래가 밀리지 않는다.
/// PR이 많으면 한 줄로 접고, prs_open이면 펼친다. 누르면 열리는 줄의 번호와 주소를 함께 돌려준다.
pub(super) fn detail_lines(
    n: &Node,
    prs_open: bool,
    titles: &PrTitles,
    now: DateTime<Utc>,
    width: usize,
) -> (Vec<Line<'static>>, Vec<(usize, String)>) {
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
    let mut pr_rows = Vec::new();
    let foldable = n.prs.len() > PR_ROWS;
    if foldable {
        let hint = if prs_open {
            "▾ (r 접기)"
        } else {
            "▸ (r 펼치기)"
        };
        lines.push(field("PR", &format!("{}개 {hint}", n.prs.len())));
    }
    if !foldable || prs_open {
        let label = if foldable { "" } else { "PR" };
        for url in n.prs.iter().rev() {
            // 제목은 앞이, 주소는 번호가 있는 끝이 중요하다
            let text_w = value_w.saturating_sub(2);
            let text = match titles.get(url) {
                Some(t) => ellipsize(&pr_label(url, t), text_w),
                None => ellipsize_start(url, text_w),
            };
            pr_rows.push((lines.len(), url.clone()));
            let mut line = field(label, &format!("{text} ↗"));
            if let Some(value) = line.spans.last_mut() {
                value.style = Style::new().fg(Color::Blue);
            }
            lines.push(line);
        }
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
    (lines, pr_rows)
}

/// 높이가 모자라면 묶음 사이의 빈 줄부터 뺀다.
pub(super) fn squeeze(mut lines: Vec<Line<'static>>, height: usize) -> Vec<Line<'static>> {
    if lines.len() > height {
        lines.retain(|l| l.width() > 0);
    }
    lines
}
