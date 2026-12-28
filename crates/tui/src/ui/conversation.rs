//! 대화 보기.

use std::collections::HashMap;

use agentree_core::conversation::{Entry, EntryKind};
use agentree_core::i18n;
use chrono::Local;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::text::{fit, wrap_parts};
use crate::app::Conversation;
use crate::search::{self, TextLine};

/// 도구 결과는 이 줄 수까지만 보여준다.
pub(super) const RESULT_LINES: usize = 8;

pub(super) fn render_conversation(frame: &mut Frame, c: &Conversation, area: Rect) {
    let width = area.width.saturating_sub(2) as usize;
    let height = area.height.saturating_sub(2) as usize;
    // 줄을 펴는 데 가장 오래 걸리므로, 폭이나 내용이 바뀔 때만 다시 한다
    let mut cache = c.lines.borrow_mut();
    if cache.as_ref().is_none_or(|(w, _)| *w != width) {
        *cache = Some((width, entry_lines(c, width)));
    }
    let lines = cache.as_ref().map_or(&[][..], |(_, lines)| lines);
    let max = lines.len().saturating_sub(height);
    let mut top = c.scroll.get().min(max);
    let matches = search::find(lines, &c.search.query);
    if let Some(target) = c.search.settle(&matches)
        && !(top..top + height).contains(&target)
    {
        top = target.saturating_sub(height / 2).min(max);
    }
    c.scroll.set(top);
    c.page.set(height.max(1));
    c.at_end.set(top == max);
    let mut marks: HashMap<usize, Vec<_>> = HashMap::new();
    for (i, m) in matches.iter().enumerate() {
        for (l, range) in m {
            let mark = (range.clone(), i == c.search.current.get());
            marks.entry(*l).or_default().push(mark);
        }
    }
    let shown: Vec<Line> = lines
        .iter()
        .enumerate()
        .skip(top)
        .take(height)
        .map(|(i, l)| match marks.get(&i) {
            Some(m) => search::paint(&l.line, m),
            None => l.line.clone(),
        })
        .collect();
    let pos = if lines.is_empty() {
        String::new()
    } else {
        format!(" {}/{} ", (top + height).min(lines.len()), lines.len())
    };
    let block = Block::bordered()
        .title(format!(
            " {} ",
            i18n::fill("conv.title", &[("title", &c.title)])
        ))
        .title_bottom(Line::from(pos).right_aligned());
    frame.render_widget(Paragraph::new(shown).block(block), area);
}

fn entry_lines(c: &Conversation, width: usize) -> Vec<TextLine> {
    let line = |line| TextLine { line, cont: false };
    match &c.entries {
        Ok(es) if es.is_empty() => vec![line(Line::raw(i18n::text("conv.empty")))],
        Ok(es) => conversation_lines(es, width),
        Err(e) => vec![line(Line::styled(e.clone(), Style::new().fg(Color::Red)))],
    }
}

/// 대화 보기의 아래 줄. 찾는 중이면 검색어와 일치 수를 보여준다.
pub(super) fn conversation_help(c: &Conversation) -> String {
    let s = &c.search;
    let at = match s.count.get() {
        _ if s.query.is_empty() => String::new(),
        0 => i18n::text("conv.no_match").to_owned(),
        n => format!("{}/{n}", s.current.get() + 1),
    };
    let hint = i18n::text("help.hint");
    let find = i18n::fill("conv.find", &[("query", &s.query)]);
    if s.typing {
        format!(" {find}▏ {at}  {}", i18n::text("conv.find_keys"))
    } else if s.query.is_empty() {
        format!(" {hint}")
    } else {
        format!(" {find} {at}  {hint}")
    }
}

/// 대화 항목을 width 칸에 맞춰 줄로 편다.
pub(super) fn conversation_lines(entries: &[Entry], width: usize) -> Vec<TextLine> {
    let dim = Style::new().fg(Color::DarkGray);
    let red = Style::new().fg(Color::Red);
    let mut out: Vec<TextLine> = Vec::new();
    let whole = |line| TextLine { line, cont: false };
    let time = |e: &Entry| {
        e.at.map(|t| t.with_timezone(&Local).format(" %H:%M:%S").to_string())
            .unwrap_or_default()
    };
    // 들여쓰기와 스타일을 주고 본문을 감싼다. limit 줄을 넘으면 자른다.
    let body = |out: &mut Vec<TextLine>,
                text: &str,
                indent: usize,
                style: Style,
                limit: usize,
                truncated: bool| {
        let pad = " ".repeat(indent);
        let mut wrapped = wrap_parts(text, width.saturating_sub(indent).max(1));
        let cut = wrapped.len() > limit;
        wrapped.truncate(limit);
        for (l, cont) in wrapped {
            let line = Line::from(vec![Span::raw(pad.clone()), Span::raw(l)]).style(style);
            out.push(TextLine { line, cont });
        }
        if cut || truncated {
            out.push(whole(Line::styled(
                format!("{pad}{}", i18n::text("conv.cut")),
                dim,
            )));
        }
    };
    for e in entries {
        match e.kind {
            EntryKind::User | EntryKind::Assistant => {
                let (mark, who, color) = if e.kind == EntryKind::User {
                    ("▶ ", i18n::text("conv.user"), Color::Cyan)
                } else {
                    ("◆ ", "Claude", Color::Green)
                };
                if !out.is_empty() {
                    out.push(whole(Line::raw("")));
                }
                out.push(whole(Line::from(vec![
                    Span::styled(
                        format!("{mark}{who}"),
                        Style::new().fg(color).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(time(e), dim),
                ])));
                body(&mut out, &e.text, 2, Style::new(), usize::MAX, e.truncated);
            }
            EntryKind::ToolCall => {
                let first = e.text.lines().next().unwrap_or("");
                let mut spans = vec![
                    Span::raw("  "),
                    Span::styled(format!("⚙ {}", e.label), Style::new().fg(Color::Yellow)),
                    Span::raw(" "),
                    Span::styled(first.to_owned(), dim),
                ];
                spans = fit(spans, width);
                out.push(whole(Line::from(spans)));
            }
            EntryKind::ToolResult => {
                let style = if e.error { red } else { dim };
                let text = if e.text.is_empty() {
                    i18n::text("conv.no_result")
                } else {
                    &e.text
                };
                body(&mut out, text, 4, style, RESULT_LINES, e.truncated);
            }
            EntryKind::Hook => {
                let first = e.text.lines().next().unwrap_or("");
                out.push(whole(Line::from(fit(
                    vec![Span::styled(
                        format!("  ⚠ {} {} {first}", i18n::text("conv.hook"), e.label),
                        red,
                    )],
                    width,
                ))));
            }
            EntryKind::Interrupt => {
                out.push(whole(Line::styled(format!("  ⏹ {}", e.text), red)));
            }
            EntryKind::Compact => {
                out.push(whole(Line::raw("")));
                out.push(whole(Line::styled(format!("── {} ──", e.text), dim)));
            }
            EntryKind::Omitted => {
                out.push(whole(Line::styled(format!("  … {}", e.text), dim)));
            }
        }
    }
    out
}
