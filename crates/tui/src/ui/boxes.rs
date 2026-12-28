//! 나무 보기의 상자와 연결선. 자리 계산은 `crate::topdown`이 한다.

use std::collections::HashMap;
use std::time::Instant;

use agentree_core::NodeKind;
use agentree_core::display::{project_name, short_model, status_symbol};
use agentree_core::i18n;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Widget};
use unicode_width::UnicodeWidthStr;

use super::style::{highlight_style, model_color, status_style};
use super::text::ellipsize;
use crate::app::{App, Row};
use crate::topdown::{self, Placed};

/// 상자 높이: 테두리 두 줄과 글 두 줄.
const BOX_H: i32 = 4;

/// 다음 깊이까지의 줄 수. 상자 사이에 연결선 한 줄이 들어간다.
const LEVEL_H: i32 = BOX_H + 1;

/// 상자 안 글의 최소·최대 폭.
const BOX_TEXT: (usize, usize) = (8, 20);

/// 글 양옆의 테두리와 여백.
const BOX_PAD: usize = 4;

/// 나무 보기: 세션을 맨 위에 두고 상자와 선으로 아래로 펼친다.
pub(super) fn render_topdown(
    frame: &mut Frame,
    app: &App,
    rows: &[Row],
    selected: usize,
    instant: Instant,
    area: Rect,
) {
    let labels: Vec<[Line; 2]> = rows.iter().map(box_lines).collect();
    let mut index = HashMap::new();
    let mut nodes = Vec::with_capacity(rows.len());
    for (i, (row, label)) in rows.iter().zip(&labels).enumerate() {
        let text = label[0].width().max(label[1].width());
        let width = text.clamp(BOX_TEXT.0, BOX_TEXT.1) + BOX_PAD;
        let parent = row.parent.and_then(|p| index.get(p).copied());
        nodes.push((parent, width as u16));
        index.insert(row.node.id.as_str(), i);
    }
    let sizes: Vec<_> = nodes.iter().map(|&(p, w)| (p, i32::from(w))).collect();
    let tree = topdown::layout(&sizes);

    let top = |b: &Placed| i32::try_from(b.level).unwrap_or(i32::MAX / LEVEL_H) * LEVEL_H;
    let sel = tree.boxes[selected];
    let (view_w, view_h) = (i32::from(area.width), i32::from(area.height));
    let bottom = tree.boxes.iter().map(|b| top(b) + BOX_H).max().unwrap_or(0);
    let (x, y) = app.topdown_scroll.get();
    let x = topdown::reveal(x, (sel.left(), sel.right()), tree.width, view_w, true);
    let y = topdown::reveal(y, (top(&sel), top(&sel) + BOX_H), bottom, view_h, false);
    app.topdown_scroll.set((x, y));

    let buf = frame.buffer_mut();
    let line = Style::new().fg(Color::DarkGray);
    for (i, b) in tree.boxes.iter().enumerate() {
        let (left, box_top) = (b.left() - x, top(b) - y);
        let kids = &tree.children[i];
        // 상자는 작은 버퍼에 그린 뒤 화면에 걸친 칸만 옮긴다
        if left < view_w && left + b.width > 0 && box_top < view_h && box_top + BOX_H > 0 {
            let look = Look {
                selected: i == selected,
                flashing: app.is_flashing(&rows[i].node.id, instant),
                up: rows[i].parent.is_some(),
                down: !kids.is_empty(),
            };
            let cells = draw_box(&labels[i], nodes[i].1, look);
            blit(&cells, buf, area, left, box_top);
        }
        // 자식들로 갈라지는 연결선 한 줄
        let (Some(&first), Some(&last)) = (kids.first(), kids.last()) else {
            continue;
        };
        let row_y = box_top + BOX_H;
        if row_y < 0 || row_y >= view_h {
            continue;
        }
        let (from, to) = (tree.boxes[first].center, tree.boxes[last].center);
        let mut turns = kids.iter().map(|&k| tree.boxes[k].center).peekable();
        for cx in from..=to {
            let down = turns.next_if_eq(&cx).is_some();
            if cx < x || cx >= x + view_w {
                continue;
            }
            let symbol = match (cx == b.center, down, cx > from, cx < to) {
                (true, true, true, true) => "┼",
                (true, false, _, _) => "┴",
                (true, true, _, _) => "│",
                (false, true, true, true) => "┬",
                (false, true, false, _) => "┌",
                (false, true, true, false) => "┐",
                (false, false, _, _) => "─",
            };
            buf.set_string(
                area.x + (cx - x) as u16,
                area.y + row_y as u16,
                symbol,
                line,
            );
        }
    }
}

/// 상자의 상태와 연결선이 닿는 쪽.
#[derive(Clone, Copy)]
struct Look {
    selected: bool,
    flashing: bool,
    up: bool,
    down: bool,
}

/// 상자 안의 두 줄: 상태·모델·접힘 표시, 그리고 제목이나 설명.
fn box_lines(row: &Row) -> [Line<'static>; 2] {
    let n = row.node;
    let model = n.model.as_deref().map_or("?", short_model).to_owned();
    let color = model_color(&model);
    let mut head = vec![
        Span::styled(status_symbol(n).to_string(), status_style(n)),
        Span::raw(" "),
        Span::styled(model, Style::new().fg(color)),
    ];
    if row.collapsed {
        head.push(Span::styled(
            format!(" ▸{}", row.hidden),
            Style::new().fg(Color::DarkGray),
        ));
    }
    let name = match n.kind {
        NodeKind::Session => {
            let title = n
                .title
                .as_deref()
                .unwrap_or_else(|| i18n::text("node.session"));
            project_name(n).map_or_else(|| title.to_owned(), |p| format!("{p} · {title}"))
        }
        NodeKind::Subagent => n
            .description
            .as_deref()
            .or(n.agent_type.as_deref())
            .unwrap_or_else(|| i18n::text("node.subagent"))
            .to_owned(),
    };
    [Line::from(head), Line::raw(ellipsize(&name, BOX_TEXT.1))]
}

fn draw_box(label: &[Line<'static>; 2], width: u16, look: Look) -> Buffer {
    let area = Rect::new(0, 0, width, BOX_H as u16);
    let mut buf = Buffer::empty(area);
    let border = if look.selected {
        Style::new()
    } else {
        Style::new().fg(Color::DarkGray)
    };
    Block::bordered()
        .border_style(border)
        .render(area, &mut buf);
    if look.up {
        buf.set_string(width / 2, 0, "┴", border);
    }
    if look.down {
        buf.set_string(width / 2, area.height - 1, "┬", border);
    }
    for (y, line) in (1..).zip(label) {
        buf.set_line(2, y, line, width.saturating_sub(BOX_PAD as u16));
    }
    if let Some(style) = highlight_style(look.selected, look.flashing) {
        buf.set_style(area, style);
    }
    buf
}

/// `src`를 화면의 (left, top)에 옮긴다. 화면 밖 칸은 버리고, 경계에 걸린 두 칸짜리 글자는 공백으로 둔다.
pub(super) fn blit(src: &Buffer, dst: &mut Buffer, area: Rect, left: i32, top: i32) {
    let (view_w, view_h) = (i32::from(area.width), i32::from(area.height));
    for sy in 0..src.area.height {
        let y = top + i32::from(sy);
        if y < 0 || y >= view_h {
            continue;
        }
        for sx in 0..src.area.width {
            let x = left + i32::from(sx);
            if x < 0 || x >= view_w {
                continue;
            }
            let mut cell = src[(sx, sy)].clone();
            if x + i32::from(cell.symbol().width() as u16) > view_w {
                cell.set_symbol(" ");
            }
            dst[(area.x + x as u16, area.y + y as u16)] = cell;
        }
    }
}
