//! 데스크톱 화면(TypeScript)이 따로 구현한 규칙이 core와 같은지 맞춰 보는 예제.
//!
//! 여기서 `testdata/parity.json`을 만들고, `desktop-ui/test/parity.test.ts`가 같은 입력에서
//! 같은 결과가 나오는지 확인한다. 규칙을 바꿨으면 `AGENTREE_UPDATE_PARITY=1 cargo test -p
//! agentree-core parity`로 파일을 다시 만들고, TypeScript 쪽도 맞춘다.

use std::path::Path;

use chrono::{DateTime, Duration, TimeZone, Utc};
use serde_json::{Value, json};

use crate::diff::diff;
use crate::display::{
    activity_sections, elapsed, format_cost, format_duration, format_tokens, project_name,
    short_model, status_label, status_symbol, token_line, versioned_model,
};
use crate::model::{Activity, Cost, HookCount, Node, NodeKind, Snapshot, Status, TokenUsage};
use crate::stats::{interval, session_stats, time_range};

fn at(min: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap() + Duration::minutes(min)
}

fn node(id: &str, kind: NodeKind, status: Status, from: i64, to: i64) -> Node {
    let mut n = Node::new(id, kind);
    n.status = status;
    n.model = Some("claude-haiku-4-5-20251001".into());
    n.started_at = Some(at(from));
    n.last_active_at = Some(at(to));
    n
}

fn activity() -> Activity {
    let mut a = Activity::default();
    // 묶음은 다섯 줄까지라 나머지가 모이고, 같은 횟수는 이름순이다
    for (name, n) in [
        ("Bash", 9),
        ("Read", 4),
        ("Edit", 4),
        ("Grep", 3),
        ("Glob", 2),
        ("Write", 1),
    ] {
        a.tools.insert(name.into(), n);
    }
    let mcp = a.mcp.entry("figma".into()).or_default();
    mcp.insert("get".into(), 2);
    a.skills.insert("한글 스킬".into(), 1);
    for (name, ok, failed, blocked) in [("PreToolUse", 20, 0, 0), ("Stop", 1, 2, 1)] {
        let count = HookCount {
            ok,
            failed,
            blocked,
        };
        a.hooks.insert(name.into(), count);
    }
    a
}

fn before() -> Snapshot {
    use NodeKind::{Session, Subagent};
    let mut s1 = node("s1", Session, Status::Running, 0, 10);
    s1.title = Some("세션".into());
    s1.project = Some("C:\\work\\api\\".into());
    s1.model = Some("claude-opus-5-5".into());
    s1.tokens = TokenUsage {
        input: 1_250,
        output: 999_950,
        cache_read: 3_450_000,
        cache_creation: 0,
    };
    let mut a = node("a", Subagent, Status::Done, 1, 4);
    a.tokens.output = 500;
    a.activity = activity();
    a.children = vec![
        node("a1", Subagent, Status::Running, 2, 3),
        node("a2", Subagent, Status::Ended, 4, 6),
    ];
    let mut b = node("b", Subagent, Status::Unknown, 4, 5);
    b.model = None;
    let mut c = node("c", Subagent, Status::Running, 5, 5);
    c.orphan = true;
    c.started_at = None;
    s1.children = vec![a, b, c];
    let mut s2 = node("s2", Session, Status::Running, 5, 6);
    s2.waiting = true;
    // 끝난 시각을 모르는 노드
    let mut s3 = node("s3", Session, Status::Ended, 7, 7);
    s3.last_active_at = None;
    Snapshot {
        sessions: vec![s3, s2, s1],
        warnings: 1,
    }
}

/// 바뀐 노드, 새 노드와 세션, 자식을 가진 채 다른 부모로 옮긴 노드.
fn after() -> Snapshot {
    let mut s = before();
    let s1 = &mut s.sessions[2];
    let mut moved = s1.children.remove(0);
    moved.status = Status::Ended;
    s1.context = Some(12);
    s1.children[0].children.push(moved);
    s1.children
        .insert(0, node("early", NodeKind::Subagent, Status::Running, 0, 1));
    s.sessions
        .insert(0, node("s4", NodeKind::Session, Status::Running, 9, 9));
    s.warnings = 3;
    s
}

fn ms(t: DateTime<Utc>) -> i64 {
    t.timestamp_millis()
}

fn facts(n: &Node, now: DateTime<Utc>, out: &mut Vec<Value>) {
    let sections: Vec<Value> = activity_sections(&n.activity)
        .iter()
        .map(|s| {
            let rows: Vec<Value> = s
                .rows
                .iter()
                .map(|r| json!({"name": r.name, "bad": r.bad, "count": r.count}))
                .collect();
            json!({"label": s.label, "total": s.total, "rows": rows})
        })
        .collect();
    out.push(json!({
        "id": n.id,
        "symbol": status_symbol(n),
        "label": status_label(n),
        "elapsed": elapsed(n, now).map(|d| d.num_milliseconds()),
        "interval": interval(n, now).map(|(s, e)| [ms(s), ms(e)]),
        "project": project_name(n),
        "tokens": token_line(&n.tokens),
        "sections": sections,
    }));
    for c in &n.children {
        facts(c, now, out);
    }
}

fn session_facts(s: &Node, now: DateTime<Utc>) -> Value {
    let st = session_stats(s, now);
    json!({
        "id": s.id,
        "range": time_range(s, now).map(|(s, e)| [ms(s), ms(e)]),
        "stats": {
            "agents": st.agents,
            "maxConcurrent": st.max_concurrent,
            "maxDepth": st.max_depth,
            "models": st.models,
            "running": st.running,
            "done": st.done,
            "ended": st.ended,
            "unknown": st.unknown,
            "tokens": st.tokens,
        },
    })
}

fn examples() -> Value {
    let now = at(12);
    let (before, after) = (before(), after());
    let mut nodes = Vec::new();
    for s in &before.sessions {
        facts(s, now, &mut nodes);
    }
    let models = [
        "claude-opus-5-5",
        "claude-haiku-4-5-20251001",
        "claude-3-5-sonnet-20241022",
        "gpt-x",
        "123",
        "",
    ];
    let tokens = [
        0,
        999,
        1_000,
        1_049,
        1_050,
        1_250,
        367_150,
        999_949,
        999_950,
        1_250_000,
        123_456_789,
    ];
    let costs = [
        (0.004, false),
        (0.125, false),
        (11.857, true),
        (1234.5, false),
    ];
    let durations = [0, 999, 59_999, 60_000, 3_599_999, 3_600_000, 90_061_000];
    json!({
        "shortModel": models.map(|m| (m, short_model(m))),
        "versionedModel": models.map(|m| (m, versioned_model(m))),
        "formatTokens": tokens.map(|n| (n, format_tokens(n))),
        "formatDuration": durations.map(|n| (n, format_duration(Duration::milliseconds(n)))),
        "formatCost": costs.map(|(usd, partial)| {
            let c = Cost { usd, partial };
            (json!(c), format_cost(&c))
        }),
        "now": ms(now),
        "nodes": nodes,
        "sessions": before.sessions.iter().map(|s| session_facts(s, now)).collect::<Vec<_>>(),
        "events": diff(&before, &after),
        "before": before,
        "after": after,
    })
}

#[test]
fn events_rebuild_the_new_snapshot() {
    let (mut s, new) = (before(), after());
    for e in diff(&s, &new) {
        s.apply(&e);
    }
    assert_eq!(s, new);
}

#[test]
fn parity_file_is_up_to_date() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/parity.json");
    let now = examples();
    if std::env::var_os("AGENTREE_UPDATE_PARITY").is_some() {
        let text = serde_json::to_string_pretty(&now).unwrap() + "\n";
        std::fs::write(&path, text).unwrap();
        return;
    }
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(
        saved == now,
        "testdata/parity.json이 지금 규칙과 다릅니다. parity.rs 맨 위 설명대로 다시 만드세요."
    );
}
