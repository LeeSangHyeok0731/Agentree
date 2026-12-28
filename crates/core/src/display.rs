use chrono::{DateTime, Duration, Utc};

use std::collections::BTreeMap;

use crate::github::pr_number;
use crate::i18n::{fill, text};
use crate::model::{Activity, Cost, Node, Status, TokenUsage};

/// "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다.
pub fn short_model(model: &str) -> &str {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    m.split('-')
        .find(|s| s.chars().any(char::is_alphabetic))
        .unwrap_or(m)
}

/// "claude-haiku-4-5-20251001" → "haiku-4-5". 버전은 남기고 날짜는 뗀다.
pub fn versioned_model(model: &str) -> &str {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    match m.rsplit_once('-') {
        Some((head, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => m,
    }
}

/// ● 실행 중, ◐ 입력 대기, ✓ 완료, ○ 종료, ? 알 수 없음 또는 부모 불명
pub fn status_symbol(node: &Node) -> char {
    if node.orphan {
        return '?';
    }
    if node.waiting {
        return '◐';
    }
    match node.status {
        Status::Running => '●',
        Status::Done => '✓',
        Status::Ended => '○',
        Status::Unknown => '?',
    }
}

/// 화면이나 터미널로 내보낼 한 줄. 제어 문자(줄바꿈, 터미널 명령)와 글자 방향을 바꾸는 문자를 공백으로 바꾼다.
/// 제목과 설명은 기록 파일에서 온 글이라 무엇이든 들어 있을 수 있다.
pub fn plain(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    text.chars()
        .map(|c| if hidden(c) { ' ' } else { c })
        .collect()
}

/// 세션이 속한 폴더의 이름(경로의 마지막 부분). 여러 폴더를 함께 볼 때만 있다.
pub fn project_name(node: &Node) -> Option<&str> {
    let path = node.project.as_deref()?;
    path.rsplit(['/', '\\']).find(|p| !p.is_empty())
}

/// 상세 패널용 상태 이름.
pub fn status_label(node: &Node) -> &'static str {
    if node.waiting {
        return text("status.waiting");
    }
    match node.status {
        Status::Running => text("status.running"),
        Status::Done => text("status.done"),
        Status::Ended => text("status.ended"),
        Status::Unknown => text("status.unknown"),
    }
}

/// 실행 중이면 현재 시각까지, 아니면 마지막 활동 시각까지의 경과 시간.
pub fn elapsed(node: &Node, now: DateTime<Utc>) -> Option<Duration> {
    let start = node.started_at?;
    let end = if node.status == Status::Running {
        now
    } else {
        node.last_active_at.unwrap_or(start)
    };
    Some((end - start).max(Duration::zero()))
}

/// 1시간 미만은 "1m 43s", 이상은 "2h 05m".
pub fn format_duration(d: Duration) -> String {
    let secs = d.num_seconds().max(0);
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

/// 상세 패널에서 묶음 하나에 보여주는 줄 수. 넘으면 나머지를 "그 밖 N종" 한 줄로 모은다.
pub const SECTION_ROWS: usize = 5;

/// 상세 패널의 활동 묶음(도구, MCP, 스킬, 훅).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub label: &'static str,
    pub total: u32,
    pub rows: Vec<SectionRow>,
}

/// 묶음 안의 한 줄. 많이 쓴 것이 먼저 온다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRow {
    pub name: String,
    /// 훅의 "실패 1, 차단 2". 없으면 빈 문자열.
    pub bad: String,
    pub count: u32,
}

/// 비어 있지 않은 활동 묶음들. MCP는 "서버 · 도구"로 적는다.
pub fn activity_sections(a: &Activity) -> Vec<Section> {
    let row = |name: String, count: u32| SectionRow {
        name,
        bad: String::new(),
        count,
    };
    let counts = |m: &BTreeMap<String, u32>| -> Vec<SectionRow> {
        m.iter().map(|(k, n)| row(k.clone(), *n)).collect()
    };
    let mcp: Vec<_> = a
        .mcp
        .iter()
        .flat_map(|(server, tools)| {
            tools
                .iter()
                .map(move |(tool, n)| row(format!("{server} · {tool}"), *n))
        })
        .collect();
    let hooks: Vec<_> = a
        .hooks
        .iter()
        .map(|(event, h)| {
            let bad = [("section.failed", h.failed), ("section.blocked", h.blocked)]
                .iter()
                .filter(|b| b.1 > 0)
                .map(|(key, n)| fill(key, &[("n", n)]))
                .collect::<Vec<_>>()
                .join(", ");
            SectionRow {
                name: event.clone(),
                bad,
                count: h.ok + h.failed + h.blocked,
            }
        })
        .collect();
    [
        (text("section.tools"), counts(&a.tools)),
        (text("section.mcp"), mcp),
        (text("section.skills"), counts(&a.skills)),
        (text("section.hooks"), hooks),
    ]
    .into_iter()
    .filter(|(_, rows)| !rows.is_empty())
    .map(|(label, rows)| section(label, rows))
    .collect()
}

fn section(label: &'static str, mut rows: Vec<SectionRow>) -> Section {
    let sum = |rows: &[SectionRow]| rows.iter().map(|r| r.count).sum::<u32>();
    // 실패나 차단이 있는 훅은 묶여 숨지 않게 앞에 둔다
    rows.sort_by(|a, b| {
        (a.bad.is_empty(), std::cmp::Reverse(a.count), &a.name).cmp(&(
            b.bad.is_empty(),
            std::cmp::Reverse(b.count),
            &b.name,
        ))
    });
    let total = sum(&rows);
    if rows.len() > SECTION_ROWS {
        let rest = rows.split_off(SECTION_ROWS - 1);
        rows.push(SectionRow {
            name: fill("section.rest", &[("n", &rest.len())]),
            bad: String::new(),
            count: sum(&rest),
        });
    }
    Section { label, total, rows }
}

/// 1000 미만은 그대로, 그 이상은 "12.3k", "4.5M".
pub fn format_tokens(n: u64) -> String {
    // 소수 서식은 딱 절반인 값을 언어마다 다르게 반올림하므로, 0.1 단위의 정수로 반올림한다
    let tenths = |unit: u64| {
        let t = n / (unit / 10) + u64::from(n % (unit / 10) >= unit / 20);
        format!("{}.{}", t / 10, t % 10)
    };
    // 반올림해서 "1000.0k"가 되는 값부터 M으로 적는다
    if n < 1_000 {
        n.to_string()
    } else if n < 999_950 {
        tenths(1_000) + "k"
    } else {
        tenths(1_000_000) + "M"
    }
}

/// 상세 패널에 PR을 접지 않고 보여주는 최대 수. 이보다 많으면 한 줄로 접는다.
pub const PR_ROWS: usize = 3;

/// "#10 제목". 화면의 PR 한 줄에 쓴다.
pub fn pr_label(url: &str, title: &str) -> String {
    match pr_number(url) {
        Some(n) => format!("#{n} {title}"),
        None => title.to_owned(),
    }
}

/// "API 기준 $15.38". 빠진 비용이 있으면 "API 기준 $15.38 이상".
pub fn format_cost(c: &Cost) -> String {
    let usd = (c.usd * 100.0).round() / 100.0;
    let usd = format!("{usd:.2}");
    if c.partial {
        fill("cost.partial", &[("usd", &usd)])
    } else {
        fill("cost.exact", &[("usd", &usd)])
    }
}

/// "입력 1.2k · 출력 45.3k · 캐시 읽기 3.4M · 캐시 쓰기 120.0k". 쓴 것이 없으면 None.
pub fn token_line(t: &TokenUsage) -> Option<String> {
    (*t != TokenUsage::default()).then(|| {
        [
            (text("tokens.input"), t.input),
            (text("tokens.output"), t.output),
            (text("tokens.cache_read"), t.cache_read),
            (text("tokens.cache_write"), t.cache_creation),
        ]
        .map(|(label, n)| format!("{label} {}", format_tokens(n)))
        .join(" · ")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_name_is_the_last_folder() {
        let mut n = Node::new("s", NodeKind::Session);
        assert_eq!(project_name(&n), None);
        for (path, want) in [("C:\\work\\앱\\", "앱"), ("/home/me/api", "api")] {
            n.project = Some(path.into());
            assert_eq!(project_name(&n), Some(want));
        }
    }
    use crate::model::NodeKind;
    use chrono::TimeZone;

    #[test]
    fn tokens_use_k_and_m() {
        let cases = [
            (0, "0"),
            (999, "999"),
            (1_000, "1.0k"),
            (45_320, "45.3k"),
            (999_949, "999.9k"),
            (999_950, "1.0M"),
            (3_400_000, "3.4M"),
        ];
        for (n, want) in cases {
            assert_eq!(format_tokens(n), want);
        }
        assert_eq!(token_line(&TokenUsage::default()), None);
        let t = TokenUsage {
            input: 1_200,
            output: 7,
            cache_read: 3_400_000,
            cache_creation: 0,
        };
        assert_eq!(
            token_line(&t).as_deref(),
            Some("입력 1.2k · 출력 7 · 캐시 읽기 3.4M · 캐시 쓰기 0")
        );
    }

    #[test]
    fn plain_blanks_terminal_commands_and_direction_marks() {
        assert_eq!(plain("a\u{1b}[2Jb\r\nc\u{9b}d"), "a [2Jb  c d");
        assert_eq!(plain("x\u{202e}y\u{2066}z"), "x y z");
        assert_eq!(plain("한글 — ✓ 👩‍💻"), "한글 — ✓ 👩‍💻");
    }

    #[test]
    fn status_labels() {
        let mut n = Node::new("x", NodeKind::Subagent);
        n.status = Status::Running;
        assert_eq!(status_label(&n), "실행 중");
        n.status = Status::Done;
        assert_eq!(status_label(&n), "완료");
        n.status = Status::Ended;
        assert_eq!(status_label(&n), "종료");
        n.status = Status::Unknown;
        assert_eq!(status_label(&n), "알 수 없음");
    }

    #[test]
    fn short_model_names() {
        assert_eq!(short_model("claude-opus-5-5"), "opus");
        assert_eq!(short_model("claude-haiku-5-5"), "haiku");
        assert_eq!(short_model("sonnet"), "sonnet");
        assert_eq!(short_model("claude-3-5-sonnet-20241022"), "sonnet");
    }

    #[test]
    fn versioned_model_names() {
        assert_eq!(versioned_model("claude-opus-5-5"), "opus-5-5");
        assert_eq!(versioned_model("claude-haiku-4-5-20251001"), "haiku-4-5");
        assert_eq!(versioned_model("claude-3-5-sonnet-20241022"), "3-5-sonnet");
        assert_eq!(versioned_model("sonnet"), "sonnet");
    }

    #[test]
    fn symbols() {
        let mut n = Node::new("x", NodeKind::Subagent);
        n.status = Status::Running;
        assert_eq!(status_symbol(&n), '●');
        n.status = Status::Done;
        assert_eq!(status_symbol(&n), '✓');
        n.orphan = true;
        assert_eq!(status_symbol(&n), '?');
    }

    #[test]
    fn elapsed_running_uses_now_and_done_uses_last_activity() {
        let t0 = Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap();
        let mut n = Node::new("x", NodeKind::Subagent);
        n.started_at = Some(t0);
        n.last_active_at = Some(t0 + Duration::seconds(103));
        n.status = Status::Done;
        assert_eq!(
            elapsed(&n, t0 + Duration::hours(1)),
            Some(Duration::seconds(103))
        );
        n.status = Status::Running;
        assert_eq!(
            elapsed(&n, t0 + Duration::seconds(200)),
            Some(Duration::seconds(200))
        );
    }

    #[test]
    fn durations_format() {
        assert_eq!(format_duration(Duration::seconds(103)), "1m 43s");
        assert_eq!(format_duration(Duration::seconds(7500)), "2h 05m");
        assert_eq!(format_duration(Duration::seconds(-5)), "0m 00s");
    }

    #[test]
    fn activity_sections_sort_and_group_the_rest() {
        use crate::model::HookCount;
        let mut a = Activity::default();
        assert!(activity_sections(&a).is_empty());
        a.tools.insert("Read".into(), 5);
        a.tools.insert("Bash".into(), 12);
        a.tools.insert("Edit".into(), 5);
        a.mcp
            .entry("figma".into())
            .or_default()
            .insert("get".into(), 1);
        a.skills.insert("superpowers:brainstorming".into(), 1);
        a.hooks.insert(
            "SubagentStart".into(),
            HookCount {
                ok: 1,
                failed: 0,
                blocked: 0,
            },
        );
        a.hooks.insert(
            "PostToolUse".into(),
            HookCount {
                ok: 18,
                failed: 1,
                blocked: 1,
            },
        );
        let row = |name: &str, bad: &str, count| SectionRow {
            name: name.into(),
            bad: bad.into(),
            count,
        };
        let got = activity_sections(&a);
        let labels: Vec<_> = got.iter().map(|s| (s.label, s.total)).collect();
        assert_eq!(labels, [("도구", 22), ("MCP", 1), ("스킬", 1), ("훅", 21)]);
        assert_eq!(
            got[0].rows,
            [row("Bash", "", 12), row("Edit", "", 5), row("Read", "", 5)]
        );
        assert_eq!(got[1].rows, [row("figma · get", "", 1)]);
        assert_eq!(
            got[3].rows,
            [
                row("PostToolUse", "실패 1, 차단 1", 20),
                row("SubagentStart", "", 1)
            ]
        );

        // 다섯 줄을 넘으면 넷만 남기고 나머지를 더한다
        for name in ["Glob", "Grep", "Write"] {
            a.tools.insert(name.into(), 2);
        }
        let tools = &activity_sections(&a)[0];
        assert_eq!(tools.total, 28);
        assert_eq!(tools.rows.len(), SECTION_ROWS);
        assert_eq!(tools.rows[3], row("Glob", "", 2));
        assert_eq!(tools.rows[4], row("그 밖 2종", "", 4));
    }
}
