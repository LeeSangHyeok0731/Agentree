use chrono::{DateTime, Duration, Utc};

use std::collections::BTreeMap;

use crate::model::{Activity, Node, Status, TokenUsage};

/// "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다.
pub fn short_model(model: &str) -> &str {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    m.split('-')
        .find(|s| s.chars().any(char::is_alphabetic))
        .unwrap_or(m)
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
        return "입력 대기";
    }
    match node.status {
        Status::Running => "실행 중",
        Status::Done => "완료",
        Status::Ended => "종료",
        Status::Unknown => "알 수 없음",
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

/// 상세 패널의 활동 줄들: (라벨, 값). 비어 있는 항목은 넣지 않고, MCP는 서버마다 한 줄.
/// 많은 순, 같으면 이름순. 예: ("도구", "Bash 12 · Read 5"), ("훅", "PostToolUse 20 (실패 1)")
pub fn activity_lines(a: &Activity) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if !a.tools.is_empty() {
        out.push(("도구", counts(&a.tools)));
    }
    for (server, tools) in &a.mcp {
        out.push(("MCP", format!("{server}: {}", counts(tools))));
    }
    if !a.skills.is_empty() {
        out.push(("스킬", counts(&a.skills)));
    }
    if !a.hooks.is_empty() {
        let mut hooks: Vec<_> = a.hooks.iter().collect();
        hooks.sort_by(|x, y| {
            let total = |h: &crate::model::HookCount| h.ok + h.failed + h.blocked;
            total(y.1).cmp(&total(x.1)).then_with(|| x.0.cmp(y.0))
        });
        let text = hooks
            .into_iter()
            .map(|(event, h)| {
                let mut s = format!("{event} {}", h.ok + h.failed + h.blocked);
                let mut bad = Vec::new();
                if h.failed > 0 {
                    bad.push(format!("실패 {}", h.failed));
                }
                if h.blocked > 0 {
                    bad.push(format!("차단 {}", h.blocked));
                }
                if !bad.is_empty() {
                    s.push_str(&format!(" ({})", bad.join(", ")));
                }
                s
            })
            .collect::<Vec<_>>()
            .join(" · ");
        out.push(("훅", text));
    }
    out
}

/// 1000 미만은 그대로, 그 이상은 "12.3k", "4.5M".
pub fn format_tokens(n: u64) -> String {
    // 반올림해서 "1000.0k"가 되는 값부터 M으로 적는다
    if n < 1_000 {
        n.to_string()
    } else if n < 999_950 {
        format!("{:.1}k", n as f64 / 1e3)
    } else {
        format!("{:.1}M", n as f64 / 1e6)
    }
}

/// "입력 1.2k · 출력 45.3k · 캐시 읽기 3.4M · 캐시 쓰기 120.0k". 쓴 것이 없으면 None.
pub fn token_line(t: &TokenUsage) -> Option<String> {
    (*t != TokenUsage::default()).then(|| {
        [
            ("입력", t.input),
            ("출력", t.output),
            ("캐시 읽기", t.cache_read),
            ("캐시 쓰기", t.cache_creation),
        ]
        .map(|(label, n)| format!("{label} {}", format_tokens(n)))
        .join(" · ")
    })
}

fn counts(m: &BTreeMap<String, u32>) -> String {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    v.into_iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect::<Vec<_>>()
        .join(" · ")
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
    fn activity_lines_sort_and_skip_empty() {
        use crate::model::HookCount;
        let mut a = Activity::default();
        assert!(activity_lines(&a).is_empty());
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
        assert_eq!(
            activity_lines(&a),
            vec![
                ("도구", "Bash 12 · Edit 5 · Read 5".to_string()),
                ("MCP", "figma: get 1".to_string()),
                ("스킬", "superpowers:brainstorming 1".to_string()),
                (
                    "훅",
                    "PostToolUse 20 (실패 1, 차단 1) · SubagentStart 1".to_string()
                ),
            ]
        );
    }
}
