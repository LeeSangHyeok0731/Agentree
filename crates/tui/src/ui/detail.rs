//! 오른쪽 창: 선택한 노드의 상세 정보.

use std::num::NonZeroU16;

use agentree_core::display::{
    PR_ROWS, activity_sections, elapsed, format_cost, format_duration, format_tokens, pr_label,
    status_label, versioned_model,
};
use agentree_core::i18n::{self, Lang};
use agentree_core::stats::total_tokens;
use agentree_core::{Node, NodeKind, TokenUsage};
use chrono::{DateTime, Utc};
use ratatui::Frame;
use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use unicode_width::UnicodeWidthStr;

use super::text::{ellipsize, ellipsize_start, pad_left};
use crate::app::{App, PrTitles};

/// 상세 패널의 표를 이 폭까지만 넓힌다. 더 넓으면 이름과 숫자가 멀어져 읽기 어렵다.
const TABLE_W: usize = 44;

/// 숫자 칸의 폭 ("120.0k", "합계"와 앞 여백). 이름이 잘리면 여백을 줄인다.
const NUM_W: usize = 9;

/// 이름을 알아보는 데 필요한 폭.
const MIN_NAME_W: usize = 8;

/// 라벨과 값 사이의 여백.
const LABEL_GAP: usize = 2;

/// 왼쪽 라벨의 키. 이 중 가장 긴 것에 라벨 칸을 맞춘다.
pub(super) const LABELS: [&str; 9] = [
    "detail.title",
    "detail.folder",
    "detail.model",
    "detail.history",
    "detail.description",
    "detail.role",
    "detail.status",
    "detail.time",
    "detail.cost",
];

/// 라벨 칸의 폭. 뒤 여백은 뺀 값이다.
pub(super) fn label_width(lang: Lang) -> usize {
    let widths = LABELS.iter().map(|key| i18n::text_in(lang, key).width());
    widths.max().unwrap_or(0)
}

/// 숫자 칸의 폭. `columns`칸을 `room`에 나눠 넣고, 가장 긴 숫자와 여백 한 칸은 지킨다.
fn number_width(room: usize, columns: usize, longest: usize) -> usize {
    (room / columns.max(1)).min(NUM_W).max(longest + 1)
}

pub(super) fn render_detail(frame: &mut Frame, app: &App, now: DateTime<Utc>, area: Rect) {
    let mut block = Block::bordered().title(format!(" {} ", i18n::text("detail.heading")));
    if app.detail.focused {
        block = block.border_style(Style::new().fg(Color::Cyan));
    }
    match app.selected_node() {
        Some(n) => {
            let inner = block.inner(area);
            let (lines, pr_rows) =
                detail_lines(n, app.prs_open(n), &app.pr_titles, now, inner.width.into());
            let height = usize::from(inner.height);
            let lines = squeeze(lines, height);
            let (total, max) = (lines.len(), lines.len().saturating_sub(height));
            let pane = &app.detail;
            if *pane.node.borrow() != n.id {
                pane.node.replace(n.id.clone());
                pane.scroll.set(0);
            }
            let top = pane.scroll.get().min(max);
            pane.scroll.set(top);
            pane.page.set(height);
            if max > 0 {
                // 아래가 잘렸다는 것과 볼 방법을 알린다
                let key = if pane.focused { "↑ ↓" } else { "Tab" };
                let pos = format!(" {key} {}/{total} ", top + height);
                block = block.title_bottom(Line::from(pos).right_aligned());
            }
            let shown: Vec<Line> = lines.into_iter().skip(top).take(height).collect();
            let text = Paragraph::new(shown);
            frame.render_widget(text.block(block), area);
            let label_w = (label_width(i18n::current()) + LABEL_GAP) as u16;
            // PR 위로는 빈 줄이 없어서 squeeze를 거쳐도 줄 번호가 그대로다
            for (i, mut row) in inner.rows().enumerate() {
                if let Some((_, url)) = pr_rows.iter().find(|(line, _)| *line == top + i) {
                    let label = label_w.min(row.width);
                    row.x += label;
                    row.width -= label;
                    link(frame.buffer_mut(), row, url);
                }
            }
        }
        None => frame.render_widget(block, area),
    }
}

/// 이 줄의 글자를 터미널 하이퍼링크(OSC 8)로 만든다. 여는 일은 터미널이 하므로 마우스 입력을
/// 받지 않아도 되고, 글자를 끌어 선택하는 것도 그대로 된다. 모르는 터미널은 글자만 보여준다.
/// 바뀐 칸만 다시 그려도 링크가 온전하도록 칸마다 열고 닫는다.
fn link(buf: &mut Buffer, row: Rect, url: &str) {
    // 주소에 섞인 제어 문자가 터미널 명령으로 해석되지 않게 한다
    if !url.bytes().all(|b| b.is_ascii_graphic()) {
        return;
    }
    let text_w = (row.left()..row.right())
        .rev()
        .find(|x| buf[(*x, row.y)].symbol() != " ")
        .map_or(row.left(), |x| x + 1);
    let mut x = row.left();
    while x < text_w {
        let cell = &mut buf[(x, row.y)];
        let width = NonZeroU16::new(cell.symbol().width() as u16).unwrap_or(NonZeroU16::MIN);
        // id가 같으면 터미널이 한 링크로 묶는다
        let linked = format!(
            "\x1b]8;id=pr{};{url}\x1b\\{}\x1b]8;;\x1b\\",
            row.y,
            cell.symbol()
        );
        cell.set_symbol(&linked)
            .set_diff_option(CellDiffOption::ForcedWidth(width));
        x += width.get();
    }
}

const DIM: Style = Style::new().fg(Color::DarkGray);
const HEAD: Style = Style::new().add_modifier(Modifier::BOLD);

/// 링크를 걸 줄의 번호와 주소.
type PrRows = Vec<(usize, String)>;

/// 상세 패널 내용. 항목마다 한 줄이고 줄을 나누지 않아서, 값이 길어져도 아래가 밀리지 않는다.
/// PR이 많으면 한 줄로 접고, prs_open이면 펼친다. 링크를 걸 줄의 번호와 주소를 함께 돌려준다.
pub(super) fn detail_lines(
    n: &Node,
    prs_open: bool,
    titles: &PrTitles,
    now: DateTime<Utc>,
    width: usize,
) -> (Vec<Line<'static>>, PrRows) {
    let widths = Widths::new(width);
    let mut lines = widths.info(n, now);
    let (prs, pr_rows) = widths.prs(n, prs_open, titles, lines.len());
    lines.extend(prs);
    lines.extend(widths.tokens(n));
    lines.extend(widths.activity(n));
    (lines, pr_rows)
}

/// 패널 폭에 맞춘 칸의 폭과, 그 폭으로 줄을 만드는 함수들.
struct Widths {
    /// 라벨 칸. 뒤 여백을 포함한다.
    label: usize,
    value: usize,
    /// 이름과 숫자로 된 표
    table: usize,
}

impl Widths {
    fn new(width: usize) -> Self {
        let label_w = label_width(i18n::current()) + LABEL_GAP;
        Widths {
            label: label_w,
            value: width.saturating_sub(label_w),
            table: width.min(TABLE_W),
        }
    }

    fn field(&self, label: &str, value: &str) -> Line<'static> {
        let pad = " ".repeat(self.label.saturating_sub(label.width()));
        Line::from(vec![
            Span::styled(format!("{label}{pad}"), DIM),
            Span::raw(ellipsize(value, self.value)),
        ])
    }

    /// 이름은 왼쪽, 숫자는 오른쪽 끝에 맞춘다. 이름이 길면 이름을 자른다.
    fn row(
        &self,
        name: Span<'static>,
        bad: &str,
        numbers: &[String],
        num_w: usize,
        style: Style,
    ) -> Line<'static> {
        let numbers: String = numbers.iter().map(|v| pad_left(v, num_w)).collect();
        let bad = if bad.is_empty() {
            String::new()
        } else {
            format!(" {bad}")
        };
        let name_w = self.table.saturating_sub(numbers.width() + bad.width());
        let text = ellipsize(&name.content, name_w);
        let gap = " ".repeat(name_w.saturating_sub(text.width()));
        Line::from(vec![
            Span::styled(text, name.style),
            Span::raw(gap),
            Span::styled(bad, Style::new().fg(Color::Red)),
            Span::styled(numbers, style),
        ])
    }

    /// 제목, 모델, 상태, 시간, 비용.
    fn info(&self, n: &Node, now: DateTime<Utc>) -> Vec<Line<'static>> {
        let dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "-".into());
        let mut status = status_label(n).to_owned();
        if n.orphan {
            status.push_str(" · ");
            status.push_str(i18n::text("status.orphan"));
        }
        let time = elapsed(n, now)
            .map(format_duration)
            .unwrap_or_else(|| "-".into());
        let model = n
            .model
            .clone()
            .unwrap_or_else(|| i18n::text("status.unknown").into());

        let mut lines = Vec::new();
        match n.kind {
            NodeKind::Session => {
                lines.push(self.field(i18n::text("detail.title"), &dash(&n.title)));
                if let Some(p) = &n.project {
                    lines.push(
                        self.field(i18n::text("detail.folder"), &ellipsize_start(p, self.value)),
                    );
                }
                lines.push(self.field(i18n::text("detail.model"), &model));
                if n.model_history.len() > 1 {
                    let hist: Vec<&str> =
                        n.model_history.iter().map(|m| versioned_model(m)).collect();
                    lines.push(self.field(
                        i18n::text("detail.history"),
                        &ellipsize_start(&hist.join(" → "), self.value),
                    ));
                }
            }
            NodeKind::Subagent => {
                lines.push(self.field(i18n::text("detail.description"), &dash(&n.description)));
                lines.push(self.field(i18n::text("detail.role"), &dash(&n.agent_type)));
                lines.push(self.field(i18n::text("detail.model"), &model));
            }
        }
        lines.push(self.field(i18n::text("detail.status"), &status));
        lines.push(self.field(i18n::text("detail.time"), &time));
        if let Some(c) = &n.cost {
            lines.push(self.field(i18n::text("detail.cost"), &format_cost(c)));
        }
        lines
    }

    /// PR 목록. `above`는 이 위에 있는 줄의 수.
    fn prs(
        &self,
        n: &Node,
        prs_open: bool,
        titles: &PrTitles,
        above: usize,
    ) -> (Vec<Line<'static>>, PrRows) {
        let (mut lines, mut rows) = (Vec::new(), Vec::new());
        let foldable = n.prs.len() > PR_ROWS;
        if foldable {
            let count = n.prs.len();
            let hint = if prs_open {
                i18n::fill("detail.prs_open", &[("n", &count)])
            } else {
                i18n::fill("detail.prs_closed", &[("n", &count)])
            };
            lines.push(self.field("PR", &hint));
        }
        if !foldable || prs_open {
            let label = if foldable { "" } else { "PR" };
            for url in n.prs.iter().rev() {
                // 제목은 앞이, 주소는 번호가 있는 끝이 중요하다
                let text_w = self.value.saturating_sub(2);
                let text = match titles.get(url) {
                    Some(Some(t)) => ellipsize(&pr_label(url, t), text_w),
                    Some(None) => ellipsize_start(url, text_w),
                    None => ellipsize(&pr_label(url, i18n::text("detail.pr_loading")), text_w),
                };
                rows.push((above + lines.len(), url.clone()));
                let mut line = self.field(label, &format!("{text} ↗"));
                if let Some(value) = line.spans.last_mut() {
                    value.style = Style::new().fg(Color::Blue);
                }
                lines.push(line);
            }
        }
        (lines, rows)
    }

    /// 토큰 표. 쓴 토큰이 없으면 비어 있다.
    fn tokens(&self, n: &Node) -> Vec<Line<'static>> {
        // 하위 서브에이전트까지 더한 값은 자식이 있을 때만 옆 칸에 둔다
        let own = n.tokens;
        let all = total_tokens(n);
        if all == TokenUsage::default() {
            return Vec::new();
        }
        let mut lines = vec![Line::raw("")];
        let with_total = !n.children.is_empty();
        let columns = |own: String, all: String| {
            if with_total {
                vec![own, all]
            } else {
                vec![own]
            }
        };
        let titles = if with_total {
            vec![
                i18n::text("tokens.own").to_owned(),
                i18n::text("tokens.total").to_owned(),
            ]
        } else {
            Vec::new()
        };
        let mut counts: Vec<(&str, Vec<String>)> = [
            (i18n::text("tokens.input"), own.input, all.input),
            (i18n::text("tokens.output"), own.output, all.output),
            (
                i18n::text("tokens.cache_read"),
                own.cache_read,
                all.cache_read,
            ),
            (
                i18n::text("tokens.cache_write"),
                own.cache_creation,
                all.cache_creation,
            ),
        ]
        .map(|(label, own, all)| (label, columns(format_tokens(own), format_tokens(all))))
        .to_vec();
        if let Some(size) = n.context {
            // 노드마다 따로인 값이라 합계 칸은 비운다
            let numbers = columns(format_tokens(size), String::new());
            counts.push((i18n::text("tokens.context"), numbers));
        }
        let name_w = counts.iter().map(|(l, _)| l.width() + 2).max();
        let longest = counts.iter().flat_map(|(_, v)| v).map(String::len).max();
        let num_w = number_width(
            self.table.saturating_sub(name_w.unwrap_or(0)),
            if with_total { 2 } else { 1 },
            longest.unwrap_or(0),
        );
        let title = Span::styled(i18n::text("tokens.title"), HEAD);
        lines.push(self.row(title, "", &titles, num_w, DIM));
        for (label, numbers) in counts {
            let label = Span::styled(format!("  {label}"), DIM);
            lines.push(self.row(label, "", &numbers, num_w, Style::new()));
        }
        lines
    }

    /// 도구, MCP, 스킬, 훅을 쓴 횟수.
    fn activity(&self, n: &Node) -> Vec<Line<'static>> {
        let mut lines = Vec::new();
        for s in activity_sections(&n.activity) {
            lines.push(Line::raw(""));
            let label = Span::styled(s.label, HEAD);
            lines.push(self.row(label, "", &[s.total.to_string()], NUM_W, DIM));
            for r in s.rows {
                let name = Span::raw(format!("  {}", r.name));
                let count = r.count.to_string();
                let room = self.table.saturating_sub(MIN_NAME_W + 1 + r.bad.width());
                let num_w = number_width(room, 1, count.len());
                lines.push(self.row(name, &r.bad, &[count], num_w, Style::new()));
            }
        }
        lines
    }
}

/// 높이가 모자라면 묶음 사이의 빈 줄부터 뺀다.
pub(super) fn squeeze(mut lines: Vec<Line<'static>>, height: usize) -> Vec<Line<'static>> {
    if lines.len() > height {
        lines.retain(|l| l.width() > 0);
    }
    lines
}
