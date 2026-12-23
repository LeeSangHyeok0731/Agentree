//! 글자 폭에 맞춰 자르고 감싸기. 한글은 두 칸이다.

use agentree_core::display::plain;
use ratatui::text::Span;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// 폭을 넘으면 잘라 `…`를 붙인다. 줄바꿈 같은 제어 문자는 공백으로 바꾼다.
pub(super) fn ellipsize(text: &str, width: usize) -> String {
    let text = plain(text);
    if text.width() <= width {
        return text;
    }
    let mut out = String::new();
    let mut used = 1; // …
    for ch in text.chars() {
        used += ch.width().unwrap_or(0);
        if used > width {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

/// 폭을 넘으면 앞을 잘라 `…`를 붙인다. 경로처럼 끝이 중요한 글에 쓴다.
pub(super) fn ellipsize_start(text: &str, width: usize) -> String {
    let text = plain(text);
    if text.width() <= width {
        return text;
    }
    let mut used = 1; // …
    let tail: Vec<char> = text
        .chars()
        .rev()
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= width
        })
        .collect();
    std::iter::once('…').chain(tail.into_iter().rev()).collect()
}

pub(super) fn pad_left(text: &str, width: usize) -> String {
    format!("{}{text}", " ".repeat(width.saturating_sub(text.width())))
}

/// 폭에 맞게 자르고 남는 칸은 공백으로 채운다.
pub(super) fn fit(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    let mut used = 0;
    for sp in spans {
        let mut text = String::new();
        for ch in sp.content.chars() {
            let w = ch.width().unwrap_or(0);
            if used + w > width {
                break;
            }
            used += w;
            text.push(ch);
        }
        let full = text.len() == sp.content.len();
        out.push(Span::styled(text, sp.style));
        if !full {
            break;
        }
    }
    if used < width {
        out.push(Span::raw(" ".repeat(width - used)));
    }
    out
}

/// 글자 폭 기준으로 줄을 감싼다. 원래 줄바꿈은 지킨다.
pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    wrap_parts(text, width).into_iter().map(|p| p.0).collect()
}

/// `wrap`과 같고, 앞줄에서 이어지는 줄인지도 알려준다.
pub(super) fn wrap_parts(text: &str, width: usize) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim_end().replace('\t', "    ");
        let mut cur = String::new();
        let mut w = 0;
        let mut cont = false;
        for ch in raw.chars() {
            let cw = ch.width().unwrap_or(0);
            if w + cw > width && !cur.is_empty() {
                out.push((std::mem::take(&mut cur), cont));
                cont = true;
                w = 0;
            }
            cur.push(ch);
            w += cw;
        }
        out.push((cur, cont));
    }
    out
}
