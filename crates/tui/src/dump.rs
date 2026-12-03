use agentree_core::display::{elapsed, format_duration, short_model, status_symbol};
use agentree_core::{Node, NodeKind, Snapshot};
use chrono::{DateTime, Utc};

pub const EMPTY_MESSAGE: &str =
    "아직 이 폴더에서 실행된 Claude Code 세션이 없습니다. 세션이 시작되면 표시됩니다.";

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
        NodeKind::Session => n.title.clone().unwrap_or_default(),
        NodeKind::Subagent => [n.agent_type.as_deref(), n.description.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" — "),
    };
    let time = elapsed(n, now)
        .map(format_duration)
        .unwrap_or_else(|| "-".into());
    format!("{} [{model}] {label} ({time})", status_symbol(n))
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
    fn empty_snapshot_message() {
        assert_eq!(
            render_dump(&Snapshot::default(), t0()),
            format!("{EMPTY_MESSAGE}\n")
        );
    }
}
