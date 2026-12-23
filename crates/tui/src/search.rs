//! 대화 보기 안에서 글자 찾기. 화면에 그린 줄을 대상으로 한다.

use std::cell::Cell;
use std::ops::Range;

use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

/// 화면 한 줄. 폭 때문에 나뉜 줄의 뒷부분은 `cont`가 참이고 첫 span이 들여쓰기다.
#[derive(Debug)]
pub struct TextLine {
    pub line: Line<'static>,
    pub cont: bool,
}

/// 다음에 그릴 때 옮겨 갈 곳.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Jump {
    #[default]
    Stay,
    /// 검색을 시작한 자리부터 첫 번째
    First,
    Next,
    Prev,
}

#[derive(Debug, Default)]
pub struct Search {
    pub query: String,
    /// 검색어를 입력하는 중
    pub typing: bool,
    /// 검색을 시작할 때 맨 위에 보이던 줄
    pub from: usize,
    pub jump: Cell<Jump>,
    /// 지금 보고 있는 일치(0부터)와 전체 수. render가 채운다.
    pub current: Cell<usize>,
    pub count: Cell<usize>,
}

/// 일치 하나: 걸친 줄마다 (줄 번호, 그 줄 글에서의 바이트 범위).
pub type Match = Vec<(usize, Range<usize>)>;

impl Search {
    /// `jump`를 처리해 지금 볼 일치를 고른다. 옮겨 가야 하면 그 줄 번호를 돌려준다.
    pub fn settle(&self, matches: &[Match]) -> Option<usize> {
        let n = matches.len();
        self.count.set(n);
        let jump = self.jump.take();
        if n == 0 {
            self.current.set(0);
            return None;
        }
        let line = |m: &Match| m.first().map_or(0, |s| s.0);
        let cur = self.current.get().min(n - 1);
        let next = match jump {
            Jump::Stay => cur,
            Jump::First => matches
                .iter()
                .position(|m| line(m) >= self.from)
                .unwrap_or(0),
            Jump::Next => (cur + 1) % n,
            Jump::Prev => (cur + n - 1) % n,
        };
        self.current.set(next);
        (jump != Jump::Stay).then(|| line(&matches[next]))
    }
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// 대소문자를 가리지 않고 겹치지 않는 일치를 모두 찾는다. 나뉜 줄은 이어서 본다.
pub fn find(lines: &[TextLine], query: &str) -> Vec<Match> {
    let query: Vec<char> = query.chars().map(fold).collect();
    let mut out = Vec::new();
    if query.is_empty() {
        return out;
    }
    let mut text: Vec<(char, usize, Range<usize>)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if !l.cont {
            find_in(&text, &query, &mut out);
            text.clear();
        }
        let mut at = 0;
        for (k, span) in l.line.spans.iter().enumerate() {
            for c in span.content.chars() {
                let range = at..at + c.len_utf8();
                at = range.end;
                if !(l.cont && k == 0) {
                    text.push((fold(c), i, range));
                }
            }
        }
    }
    find_in(&text, &query, &mut out);
    out
}

fn find_in(text: &[(char, usize, Range<usize>)], query: &[char], out: &mut Vec<Match>) {
    let mut i = 0;
    while i + query.len() <= text.len() {
        let hit = &text[i..i + query.len()];
        if !hit.iter().map(|t| t.0).eq(query.iter().copied()) {
            i += 1;
            continue;
        }
        let mut m: Match = Vec::new();
        for (_, line, r) in hit {
            match m.last_mut() {
                Some((l, last)) if l == line => last.end = r.end,
                _ => m.push((*line, r.clone())),
            }
        }
        out.push(m);
        i += query.len();
    }
}

/// 일치한 부분을 칠한 줄. `marks`는 (범위, 지금 보고 있는 일치인지).
pub fn paint(line: &Line<'static>, marks: &[(Range<usize>, bool)]) -> Line<'static> {
    let mut spans = Vec::new();
    let mut at = 0;
    for span in &line.spans {
        let text = span.content.as_ref();
        let end = at + text.len();
        let mut done = at;
        for (r, current) in marks {
            let (s, e) = (r.start.max(done), r.end.min(end));
            if s >= e {
                continue;
            }
            let bg = if *current {
                Color::LightYellow
            } else {
                Color::DarkGray
            };
            let fg = if *current { Color::Black } else { Color::White };
            spans.push(Span::styled(text[done - at..s - at].to_owned(), span.style));
            spans.push(Span::styled(
                text[s - at..e - at].to_owned(),
                span.style.patch(Style::new().fg(fg).bg(bg)),
            ));
            done = e;
        }
        spans.push(Span::styled(text[done - at..].to_owned(), span.style));
        at = end;
    }
    spans.retain(|s| !s.content.is_empty());
    Line::from(spans).style(line.style)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(v: &[(&str, bool)]) -> Vec<TextLine> {
        v.iter()
            .map(|(t, cont)| TextLine {
                line: Line::from(vec![Span::raw("  "), Span::raw((*t).to_owned())]),
                cont: *cont,
            })
            .collect()
    }

    #[test]
    fn finds_ignoring_case_and_across_wrapped_lines() {
        let ls = lines(&[("Hello wor", false), ("ld hello", true), ("world", false)]);
        let hello = find(&ls, "HELLO");
        assert_eq!(hello, vec![vec![(0, 2..7)], vec![(1, 5..10)]]);
        // 나뉜 줄은 잇고, 다른 줄은 잇지 않는다
        let world = find(&ls, "world");
        assert_eq!(world, vec![vec![(0, 8..11), (1, 2..4)], vec![(2, 2..7)]]);
        assert!(find(&ls, "helloworld").is_empty());
        assert!(find(&ls, "").is_empty());
        assert_eq!(
            find(&lines(&[("가나다", false)]), "나다"),
            vec![vec![(0, 5..11)]]
        );
    }

    #[test]
    fn next_and_prev_wrap_around() {
        let m: Vec<Match> = [3, 8, 20].iter().map(|&l| vec![(l, 0..1)]).collect();
        let s = Search {
            from: 5,
            ..Search::default()
        };
        let go = |j| {
            s.jump.set(j);
            s.settle(&m)
        };
        assert_eq!(go(Jump::First), Some(8));
        assert_eq!(go(Jump::Stay), None);
        assert_eq!(go(Jump::Next), Some(20));
        assert_eq!(go(Jump::Next), Some(3));
        assert_eq!(go(Jump::Prev), Some(20));
        s.jump.set(Jump::Next);
        assert_eq!(s.settle(&[]), None);
        assert_eq!(s.count.get(), 0);
    }

    #[test]
    fn paint_keeps_the_text() {
        let l = Line::from(vec![Span::raw("  "), Span::raw("가나다라")]);
        let p = paint(&l, &[(2..5, false), (8..11, true)]);
        assert_eq!(p.to_string(), "  가나다라");
        let marked: Vec<&str> = p
            .spans
            .iter()
            .filter(|s| s.style.bg.is_some())
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(marked, ["가", "다"]);
    }
}
