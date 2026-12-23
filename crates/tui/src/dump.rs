use agentree_core::display::{
    elapsed, format_duration, plain, project_name, short_model, status_symbol,
};
use agentree_core::{Event, Node, NodeKind, Snapshot};
use chrono::{DateTime, Utc};

pub const EMPTY_MESSAGE: &str =
    "아직 이 폴더에서 실행된 Claude Code 세션이 없습니다. 세션이 시작되면 표시됩니다.";

/// 여러 폴더를 함께 볼 때의 안내.
pub const ALL_EMPTY_MESSAGE: &str = "켜져 있는 Claude Code가 없습니다. 실행하면 표시됩니다.";

pub fn render_dump(snapshot: &Snapshot, now: DateTime<Utc>) -> String {
    if snapshot.sessions.is_empty() {
        return format!("{EMPTY_MESSAGE}\n");
    }
    let mut out = String::new();
    for session in &snapshot.sessions {
        out.push_str(&node_line(session, now));
        out.push('\n');
        render_children(&session.children, "", now, &mut out);
    }
    if snapshot.warnings > 0 {
        out.push_str(&format!("경고: 읽지 못한 줄 {}개\n", snapshot.warnings));
    }
    out
}

fn render_children(nodes: &[Node], prefix: &str, now: DateTime<Utc>, out: &mut String) {
    for (i, n) in nodes.iter().enumerate() {
        let last = i + 1 == nodes.len();
        out.push_str(prefix);
        out.push_str(if last { "└─ " } else { "├─ " });
        out.push_str(&node_line(n, now));
        out.push('\n');
        let child_prefix = format!("{prefix}{}", if last { "   " } else { "│  " });
        render_children(&n.children, &child_prefix, now, out);
    }
}

fn node_line(n: &Node, now: DateTime<Utc>) -> String {
    let model = n.model.as_deref().map(short_model).unwrap_or("?");
    let label = match n.kind {
        NodeKind::Session => [project_name(n), n.title.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
        NodeKind::Subagent => [n.agent_type.as_deref(), n.description.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" — "),
    };
    let time = elapsed(n, now)
        .map(format_duration)
        .unwrap_or_else(|| "-".into());
    plain(&format!("{} [{model}] {label} ({time})", status_symbol(n)))
}

/// 이벤트 하나를 JSON 한 줄로. serde_json은 DEL과 C1 제어 문자를 그대로 두는데,
/// 터미널이 명령으로 받아들일 수 있어 `\u00XX`로 적는다. JSON으로 읽으면 같은 값이다.
pub fn event_line(ev: &Event) -> serde_json::Result<String> {
    let json = serde_json::to_string(ev)?;
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_control() {
            out.push_str(&format!("\\u{:04x}", u32::from(c)));
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agentree_core::Status;
    use chrono::{Duration, TimeZone};

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
    }

    fn sub(id: &str, model: &str, status: Status, secs: i64) -> Node {
        let mut n = Node::new(id, NodeKind::Subagent);
        n.model = Some(model.into());
        n.agent_type = Some("web-fetch".into());
        n.description = Some("문서 조회".into());
        n.status = status;
        n.started_at = Some(t0());
        n.last_active_at = Some(t0() + Duration::seconds(secs));
        n
    }

    #[test]
    fn renders_tree_with_branches() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.model = Some("claude-opus-5-5".into());
        s.title = Some("설계".into());
        s.status = Status::Running;
        s.started_at = Some(t0());
        let mut a = sub("a1", "claude-sonnet-5-5", Status::Done, 103);
        a.children
            .push(sub("a2", "claude-haiku-5-5", Status::Done, 5));
        s.children.push(a);
        s.children
            .push(sub("a3", "claude-haiku-5-5", Status::Done, 61));
        let snap = Snapshot {
            sessions: vec![s],
            warnings: 2,
        };

        let out = render_dump(&snap, t0() + Duration::seconds(120));
        let expected = "\
● [opus] 설계 (2m 00s)
├─ ✓ [sonnet] web-fetch — 문서 조회 (1m 43s)
│  └─ ✓ [haiku] web-fetch — 문서 조회 (0m 05s)
└─ ✓ [haiku] web-fetch — 문서 조회 (1m 01s)
경고: 읽지 못한 줄 2개
";
        assert_eq!(out, expected);
    }

    #[test]
    fn titles_cannot_send_terminal_commands() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.title = Some("a\u{1b}]0;x\u{7}b\n\u{9b}2J".into());
        let ev = Event::NodeUpdated { node: s.clone() };
        let snap = Snapshot {
            sessions: vec![s],
            warnings: 0,
        };
        let out = render_dump(&snap, t0());
        assert_eq!(out.lines().count(), 1);
        assert!(!out.trim_end().contains(char::is_control));

        let line = event_line(&ev).unwrap();
        assert!(!line.contains(char::is_control));
        let back: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(back["node"]["title"], "a\u{1b}]0;x\u{7}b\n\u{9b}2J");
    }

    #[test]
    fn empty_snapshot_message() {
        assert_eq!(
            render_dump(&Snapshot::default(), t0()),
            format!("{EMPTY_MESSAGE}\n")
        );
    }
}
