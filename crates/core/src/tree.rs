use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};

use crate::live::{Live, Turn};
use crate::model::{Node, NodeKind, Snapshot, Status, child_order, session_order};
use crate::store::{Store, SubagentState};
use crate::transcript::Transcript;

/// 마지막 기록이 이 시간 안이면 세션을 실행 중으로 본다.
pub const SESSION_ACTIVE_SECS: i64 = 5 * 60;
/// 완료 신호 없이 이 시간 넘게 조용한 서브에이전트는 상태를 알 수 없다고 본다.
pub const SUBAGENT_STALE_SECS: i64 = 30 * 60;

struct Ctx<'a> {
    store: &'a Store,
    /// 부모 id → (서브에이전트 id, 부모 불명 여부)
    children: HashMap<String, Vec<(String, bool)>>,
    results: HashSet<&'a str>,
    now: DateTime<Utc>,
    /// 살아 있는 Claude Code 프로세스의 세션 id. `None`이면 알 수 없어 시간으로 추정한다.
    live: Option<&'a Live>,
}

/// 프로세스 정보 없이 마지막 기록 시각으로 실행 중을 추정해 트리를 만든다.
pub fn build(store: &Store, now: DateTime<Utc>) -> Snapshot {
    build_with_live(store, now, None)
}

/// `live`가 있으면 세션의 실행 중 여부를 그 목록(살아 있는 프로세스)으로 판단한다.
pub fn build_with_live(store: &Store, now: DateTime<Utc>, live: Option<&Live>) -> Snapshot {
    let live = live.map(|l| without_continued(store, l));
    let live = live.as_ref();
    // Agent 도구 호출 id → 그 호출을 한 노드 id, 그리고 결과가 돌아온 호출 id 모음
    let mut call_owner: HashMap<&str, &str> = HashMap::new();
    let mut results: HashSet<&str> = HashSet::new();
    for (sid, log) in &store.sessions {
        index(&log.transcript, sid, &mut call_owner, &mut results);
    }
    for (aid, sub) in &store.subagents {
        if let Some(log) = &sub.log {
            index(&log.transcript, aid, &mut call_owner, &mut results);
        }
    }

    let mut children: HashMap<String, Vec<(String, bool)>> = HashMap::new();
    for (aid, sub) in &store.subagents {
        let parent = sub
            .meta
            .as_ref()
            .and_then(|m| m.tool_use_id.as_deref())
            .and_then(|id| call_owner.get(id).copied())
            .filter(|owner| *owner != aid.as_str());
        match parent {
            Some(p) => children
                .entry(p.to_owned())
                .or_default()
                .push((aid.clone(), false)),
            None => children
                .entry(sub.session_id.clone())
                .or_default()
                .push((aid.clone(), true)),
        }
    }

    let ctx = Ctx {
        store,
        children,
        results,
        now,
        live,
    };
    let mut placed: HashSet<String> = HashSet::new();
    let mut sessions: Vec<Node> = store
        .shown_sessions()
        .map(|(sid, log)| {
            let mut node = session_node(sid, &log.transcript, now, live);
            node.children = build_subtree(&ctx, sid, &mut placed);
            node
        })
        .collect();

    // 순환 참조 등으로 세션에서 닿지 않은 서브에이전트는 자기 세션 아래에 부모 불명으로 붙인다
    let leftovers: Vec<&String> = store
        .subagents
        .keys()
        .filter(|a| !placed.contains(*a))
        .collect();
    for aid in leftovers {
        if placed.contains(aid) {
            continue;
        }
        let sub = &store.subagents[aid];
        if let Some(session) = sessions.iter_mut().find(|s| s.id == sub.session_id) {
            placed.insert(aid.clone());
            let mut node = subagent_node(aid, sub, true, &ctx);
            node.children = build_subtree(&ctx, aid, &mut placed);
            session.children.push(node);
            session.children.sort_by(child_order);
        }
    }

    if let Some(live) = live {
        for s in &mut sessions {
            s.waiting = match live.get(&s.id) {
                Some(Turn::Asking) => true,
                // 백그라운드 서브에이전트가 끝나면 이어서 일하므로 아직 기다리는 것이 아니다
                Some(Turn::Idle) => !any_running(&s.children),
                _ => false,
            };
        }
    }

    sessions.sort_by(session_order);
    Snapshot {
        sessions,
        warnings: store.warnings,
    }
}

/// 다른 세션으로 넘긴 세션을 뺀다. 넘긴 뒤에도 원래 프로세스는 살아 있고 상태도 넘길 때의
/// 값에 멈춰 있어, 그대로 두면 같은 대화가 둘로 보인다.
fn without_continued(store: &Store, live: &Live) -> Live {
    live.iter()
        .filter(|(id, _)| {
            !store
                .sessions
                .get(*id)
                .is_some_and(|s| s.transcript.continued)
        })
        .map(|(id, turn)| (id.clone(), *turn))
        .collect()
}

fn any_running(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .any(|n| n.status == Status::Running || any_running(&n.children))
}

fn index<'a>(
    t: &'a Transcript,
    owner: &'a str,
    calls: &mut HashMap<&'a str, &'a str>,
    results: &mut HashSet<&'a str>,
) {
    for c in &t.agent_calls {
        calls.insert(c.as_str(), owner);
    }
    results.extend(t.tool_results.iter().map(String::as_str));
}

fn build_subtree(ctx: &Ctx, parent_id: &str, placed: &mut HashSet<String>) -> Vec<Node> {
    let mut out = Vec::new();
    if let Some(kids) = ctx.children.get(parent_id) {
        for (aid, orphan) in kids {
            // 먼저 표시해 두어 순환이 있어도 같은 노드를 두 번 만들지 않는다
            if !placed.insert(aid.clone()) {
                continue;
            }
            let mut node = subagent_node(aid, &ctx.store.subagents[aid], *orphan, ctx);
            node.children = build_subtree(ctx, aid, placed);
            out.push(node);
        }
    }
    out.sort_by(child_order);
    out
}

fn fill_from_transcript(n: &mut Node, t: &Transcript) {
    n.model = t.model().map(str::to_owned);
    n.model_history.clone_from(&t.model_history);
    n.started_at = t.started_at;
    n.last_active_at = t.last_active_at;
    n.tokens = t.tokens;
    n.context = t.context;
    n.cost = t.cost;
    n.prs.clone_from(&t.prs);
    n.activity = t.activity.clone();
}

fn session_node(id: &str, t: &Transcript, now: DateTime<Utc>, live: Option<&Live>) -> Node {
    let mut n = Node::new(id, NodeKind::Session);
    fill_from_transcript(&mut n, t);
    n.title = t.title();
    if let Some(live) = live {
        n.status = if live.contains_key(id) {
            Status::Running
        } else {
            Status::Ended
        };
        return n;
    }
    n.status = match t.last_active_at {
        Some(l) if now - l <= Duration::seconds(SESSION_ACTIVE_SECS) => Status::Running,
        Some(_) => Status::Ended,
        None => Status::Unknown,
    };
    n
}

fn subagent_node(id: &str, sub: &SubagentState, orphan: bool, ctx: &Ctx) -> Node {
    let mut n = Node::new(id, NodeKind::Subagent);
    if let Some(log) = &sub.log {
        fill_from_transcript(&mut n, &log.transcript);
    }
    if let Some(m) = &sub.meta {
        n.agent_type.clone_from(&m.agent_type);
        n.description.clone_from(&m.description);
        if let Some(model) = &m.model {
            n.model = Some(model.clone());
        }
    }
    n.orphan = orphan;
    n.status = subagent_status(sub, &ctx.results, ctx.now, n.last_active_at);
    // 세션 프로세스가 끝났으면 끝나지 않은 서브에이전트도 더는 돌 수 없다
    if ctx.live.is_some_and(|l| !l.contains_key(&sub.session_id))
        && matches!(n.status, Status::Running | Status::Unknown)
    {
        n.status = Status::Ended;
    }
    n
}

fn subagent_status(
    sub: &SubagentState,
    results: &HashSet<&str>,
    now: DateTime<Utc>,
    last_active: Option<DateTime<Utc>>,
) -> Status {
    let meta = sub.meta.as_ref();
    if meta.and_then(|m| m.finished) == Some(true) {
        return Status::Done;
    }
    let answered = meta
        .and_then(|m| m.tool_use_id.as_deref())
        .is_some_and(|id| results.contains(id));
    let background = meta.is_some_and(super::meta::SubagentMeta::is_background);
    if answered && !background {
        return Status::Done;
    }
    // Esc로 중단된 서브에이전트는 완료 표시 없이 멈춘다
    if sub.log.as_ref().is_some_and(|l| l.transcript.interrupted) {
        return Status::Ended;
    }
    match last_active {
        Some(l) if now - l > Duration::seconds(SUBAGENT_STALE_SECS) => Status::Unknown,
        _ => Status::Running,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn count(nodes: &[Node]) -> usize {
        nodes.iter().map(|n| 1 + count(&n.children)).sum()
    }

    #[test]
    fn two_sessions_newest_first_with_titles() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "old",
            &[
                user_text(&cwd, 0, "첫 질문"),
                assistant(&cwd, 1, "claude-opus-5-5", "m1", None),
            ],
        );
        fx.append_session(
            "new",
            &[
                ai_title("새 세션"),
                assistant(&cwd, 10, "claude-sonnet-5-5", "m2", None),
            ],
        );
        let snap = build(&fx.store(), at(12));
        let ids: Vec<_> = snap.sessions.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["new", "old"]);
        assert_eq!(snap.sessions[0].title.as_deref(), Some("새 세션"));
        assert_eq!(snap.sessions[1].title.as_deref(), Some("첫 질문"));
        assert_eq!(snap.sessions[0].status, Status::Running);
        assert_eq!(snap.sessions[1].status, Status::Ended);
        assert_eq!(snap.sessions[0].kind, NodeKind::Session);
    }

    #[test]
    fn subagent_attached_by_tool_use_id_with_meta_fields() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-opus-5-5", "m2", None)],
        );
        fx.write_meta(
            "s",
            "a1",
            &meta("t1", Some("claude-haiku-5-5"), false, false),
        );
        let snap = build(&fx.store(), at(2));
        let child = &snap.sessions[0].children[0];
        assert_eq!(child.id, "a1");
        assert_eq!(child.kind, NodeKind::Subagent);
        assert_eq!(child.model.as_deref(), Some("claude-haiku-5-5")); // meta가 우선
        assert_eq!(child.agent_type.as_deref(), Some("web-fetch"));
        assert_eq!(child.description.as_deref(), Some("Fetch docs"));
        assert!(!child.orphan);
        assert_eq!(child.title, None);
    }

    #[test]
    fn model_falls_back_to_transcript_when_meta_lacks_it() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        let snap = build(&fx.store(), at(2));
        assert_eq!(
            snap.sessions[0].children[0].model.as_deref(),
            Some("claude-haiku-5-5")
        );
    }

    #[test]
    fn nested_subagent_attached_under_its_parent_agent() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))],
        );
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-sonnet-5-5", "m2", Some("t2"))],
        );
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        fx.append_subagent(
            "s",
            "a2",
            &[assistant(&cwd, 2, "claude-haiku-5-5", "m3", None)],
        );
        fx.write_meta("s", "a2", &meta("t2", None, false, false));
        let snap = build(&fx.store(), at(3));
        let a1 = &snap.sessions[0].children[0];
        assert_eq!(a1.id, "a1");
        assert_eq!(a1.children[0].id, "a2");
        assert_eq!(snap.sessions[0].children.len(), 1);
    }

    #[test]
    fn unknown_parent_becomes_orphan_under_session() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)],
        );
        fx.write_meta("s", "a1", &meta("t-missing", None, false, false));
        let snap = build(&fx.store(), at(2));
        assert!(snap.sessions[0].children[0].orphan);
    }

    #[test]
    fn parent_cycle_does_not_loop_or_lose_nodes() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        fx.append_subagent(
            "s",
            "a1",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", Some("tb"))],
        );
        fx.write_meta("s", "a1", &meta("ta", None, false, false));
        fx.append_subagent(
            "s",
            "a2",
            &[assistant(&cwd, 2, "claude-haiku-5-5", "m3", Some("ta"))],
        );
        fx.write_meta("s", "a2", &meta("tb", None, false, false));
        let snap = build(&fx.store(), at(3));
        assert_eq!(count(&snap.sessions), 3);
    }

    #[test]
    fn subagent_status_rules() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[
                assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("fg-done")),
                assistant(&cwd, 0, "claude-opus-5-5", "m2", Some("fg-run")),
                assistant(&cwd, 0, "claude-opus-5-5", "m3", Some("bg-run")),
                assistant(&cwd, 0, "claude-opus-5-5", "m4", Some("bg-fin")),
                assistant(&cwd, 0, "claude-opus-5-5", "m5", Some("stale")),
                tool_result(&cwd, 5, "fg-done"),
                tool_result(&cwd, 5, "bg-run"),
            ],
        );
        let cases = [
            ("a-fg-done", "fg-done", false, false, 1),
            ("a-fg-run", "fg-run", false, false, 50),
            ("a-bg-run", "bg-run", true, false, 50),
            ("a-bg-fin", "bg-fin", true, true, 50),
            ("a-stale", "stale", false, false, 1),
        ];
        for (aid, tid, bg, fin, last_min) in cases {
            fx.append_subagent(
                "s",
                aid,
                &[assistant(&cwd, last_min, "claude-haiku-5-5", aid, None)],
            );
            fx.write_meta("s", aid, &meta(tid, None, bg, fin));
        }
        let snap = build(&fx.store(), at(55));
        let status = |id: &str| {
            snap.sessions[0]
                .children
                .iter()
                .find(|n| n.id == id)
                .unwrap()
                .status
        };
        assert_eq!(status("a-fg-done"), Status::Done);
        assert_eq!(status("a-fg-run"), Status::Running);
        assert_eq!(status("a-bg-run"), Status::Running); // 백그라운드는 tool_result로 끝나지 않는다
        assert_eq!(status("a-bg-fin"), Status::Done);
        assert_eq!(status("a-stale"), Status::Unknown); // 54분 동안 기록 없음
    }

    #[test]
    fn live_processes_decide_session_status() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "quiet",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)],
        );
        fx.append_session(
            "closed",
            &[assistant(&cwd, 59, "claude-opus-5-5", "m2", None)],
        );
        let live = Live::from([("quiet".to_owned(), Turn::Unknown)]);
        let snap = build_with_live(&fx.store(), at(60), Some(&live));
        let status = |id: &str| snap.sessions.iter().find(|n| n.id == id).unwrap().status;
        // 한 시간 조용해도 프로세스가 살아 있으면 실행 중, 방금 기록했어도 프로세스가 없으면 종료
        assert_eq!(status("quiet"), Status::Running);
        assert_eq!(status("closed"), Status::Ended);
        // 프로세스 정보가 없으면 예전처럼 시간으로 추정한다
        let snap = build(&fx.store(), at(60));
        assert_eq!(
            snap.sessions
                .iter()
                .find(|n| n.id == "closed")
                .unwrap()
                .status,
            Status::Running
        );
    }

    #[test]
    fn subagents_of_dead_session_are_ended_but_done_stays() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[
                assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t-done")),
                assistant(&cwd, 0, "claude-opus-5-5", "m2", Some("t-run")),
                tool_result(&cwd, 1, "t-done"),
            ],
        );
        for (aid, tid) in [("a-done", "t-done"), ("a-run", "t-run")] {
            fx.append_subagent(
                "s",
                aid,
                &[assistant(&cwd, 1, "claude-haiku-5-5", aid, None)],
            );
            fx.write_meta("s", aid, &meta(tid, None, false, false));
        }
        let status = |snap: &Snapshot, id: &str| {
            snap.sessions[0]
                .children
                .iter()
                .find(|n| n.id == id)
                .unwrap()
                .status
        };
        let none = Live::new();
        let dead = build_with_live(&fx.store(), at(2), Some(&none));
        assert_eq!(status(&dead, "a-done"), Status::Done);
        assert_eq!(status(&dead, "a-run"), Status::Ended);
        let alive = Live::from([("s".to_owned(), Turn::Unknown)]);
        let live = build_with_live(&fx.store(), at(2), Some(&alive));
        assert_eq!(status(&live, "a-run"), Status::Running);
    }

    #[test]
    fn idle_session_waits_unless_a_subagent_is_still_running() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t-bg"))],
        );
        let look = |turn: Turn| {
            let live = Live::from([("s".to_owned(), turn)]);
            let snap = build_with_live(&fx.store(), at(2), Some(&live));
            (snap.sessions[0].status, snap.sessions[0].waiting)
        };
        assert_eq!(look(Turn::Idle), (Status::Running, true));
        assert_eq!(look(Turn::Busy), (Status::Running, false));
        assert_eq!(look(Turn::Unknown), (Status::Running, false));

        fx.append_subagent(
            "s",
            "a-bg",
            &[assistant(&cwd, 1, "claude-haiku-5-5", "a1", None)],
        );
        fx.write_meta("s", "a-bg", &meta("t-bg", None, true, false));
        assert_eq!(look(Turn::Idle), (Status::Running, false));
        // 허락을 기다리는 것은 서브에이전트가 돌고 있어도 사람이 필요하다
        assert_eq!(look(Turn::Asking), (Status::Running, true));
    }

    #[test]
    fn session_moved_to_background_runs_only_in_its_new_record() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        let talk = [
            user_text(&cwd, 0, "질문"),
            assistant(&cwd, 1, "claude-opus-5-5", "m1", None),
        ];
        fx.append_session("old", &talk);
        fx.append_session("new", &talk);
        fx.append_session("old", &[continued_in(2, "new")]);
        // 원래 프로세스는 넘긴 뒤에도 살아 있고, 상태는 넘길 때의 busy로 멈춰 있다
        let live = Live::from([
            ("old".to_owned(), Turn::Busy),
            ("new".to_owned(), Turn::Idle),
        ]);
        let look = |id: &str| {
            let snap = build_with_live(&fx.store(), at(3), Some(&live));
            let n = snap.sessions.iter().find(|n| n.id == id).unwrap();
            (n.status, n.waiting)
        };
        assert_eq!(look("old"), (Status::Ended, false));
        assert_eq!(look("new"), (Status::Running, true));

        // 넘기면서 남는 중단 표시는 돌아온 것이 아니다
        fx.append_session(
            "old",
            &[user_text(&cwd, 2, "[Request interrupted by user]")],
        );
        assert_eq!(look("old"), (Status::Ended, false));

        // 원래 세션으로 돌아와 새로 지시하면 다시 실행 중이다
        fx.append_session("old", &[user_text(&cwd, 4, "이어서")]);
        assert_eq!(look("old"), (Status::Running, false));
    }

    #[test]
    fn interrupted_background_subagent_is_ended() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t-bg"))],
        );
        fx.append_subagent(
            "s",
            "a-bg",
            &[
                assistant(&cwd, 1, "claude-haiku-5-5", "a1", None),
                user_text(&cwd, 2, "[Request interrupted by user for tool use]"),
            ],
        );
        fx.write_meta("s", "a-bg", &meta("t-bg", None, true, false));
        let snap = build(&fx.store(), at(3));
        assert_eq!(snap.sessions[0].children[0].status, Status::Ended);
    }

    #[test]
    fn session_keeps_model_history() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session(
            "s",
            &[
                assistant(&cwd, 0, "claude-opus-5-5", "m1", None),
                assistant(&cwd, 1, "claude-sonnet-5-5", "m2", None),
            ],
        );
        let snap = build(&fx.store(), at(2));
        let s = &snap.sessions[0];
        assert_eq!(s.model.as_deref(), Some("claude-sonnet-5-5"));
        assert_eq!(
            s.model_history,
            vec!["claude-opus-5-5", "claude-sonnet-5-5"]
        );
        assert_eq!(s.tokens.input, 20);
    }
}
