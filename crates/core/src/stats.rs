//! 타임라인과 요약 보기에 쓰는 계산. 화면(TUI, 데스크톱)과 상관없는 순수 함수.

use chrono::{DateTime, Utc};

use crate::display::{short_model, status_symbol};
use crate::model::{Node, NodeKind, Status, TokenUsage};

/// 노드가 활동한 구간 [시작, 끝]. 끝은 실행 중이면 now, 아니면 마지막 활동 시각.
pub fn interval(node: &Node, now: DateTime<Utc>) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let start = node.started_at?;
    let end = if node.status == Status::Running {
        now
    } else {
        node.last_active_at.unwrap_or(start)
    };
    Some((start, end.max(start)))
}

/// 세션 타임라인의 시간 범위: 서브에이전트들의 최소 시작 ~ 최대 끝.
/// 서브에이전트가 없거나 시각을 모르면 세션 자신의 구간.
pub fn time_range(session: &Node, now: DateTime<Utc>) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let mut range: Option<(DateTime<Utc>, DateTime<Utc>)> = None;
    walk(&session.children, 1, &mut |n, _| {
        if let Some((s, e)) = interval(n, now) {
            range = Some(match range {
                None => (s, e),
                Some((rs, re)) => (rs.min(s), re.max(e)),
            });
        }
    });
    range.or_else(|| interval(session, now))
}

/// 범위를 width칸으로 나눴을 때 구간이 차지하는 (시작 칸, 칸 수).
/// 범위 밖은 잘라 내고, 겹치는 부분이 있으면 최소 한 칸은 준다.
pub fn bar_cells(
    range: (DateTime<Utc>, DateTime<Utc>),
    span: (DateTime<Utc>, DateTime<Utc>),
    width: usize,
) -> Option<(usize, usize)> {
    if width == 0 {
        return None;
    }
    let (rs, re) = range;
    let (s, e) = (span.0.max(rs), span.1.min(re));
    if e < s {
        return None;
    }
    let total = (re - rs).num_milliseconds();
    if total <= 0 {
        return Some((0, width));
    }
    let pos = |t: DateTime<Utc>| (t - rs).num_milliseconds() as f64 / total as f64 * width as f64;
    let start = (pos(s).floor() as usize).min(width - 1);
    let end = (pos(e).ceil() as usize).clamp(start + 1, width);
    Some((start, end - start))
}

/// 요약 보기의 세션 통계. 필터와 상관없이 모든 자손 서브에이전트를 센다.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SessionStats {
    pub agents: usize,
    pub max_concurrent: usize,
    pub max_depth: usize,
    /// (짧은 모델 이름, 수). 많은 순, 같으면 이름순.
    pub models: Vec<(String, usize)>,
    pub running: usize,
    pub done: usize,
    pub ended: usize,
    pub unknown: usize,
    /// 세션 자신과 모든 자손이 쓴 토큰
    pub tokens: TokenUsage,
}

/// 노드와 모든 자손이 쓴 토큰의 합.
pub fn total_tokens(node: &Node) -> TokenUsage {
    let mut sum = node.tokens;
    for c in &node.children {
        sum.add(&total_tokens(c));
    }
    sum
}

pub fn session_stats(session: &Node, now: DateTime<Utc>) -> SessionStats {
    let mut st = SessionStats {
        tokens: total_tokens(session),
        ..SessionStats::default()
    };
    let mut models: Vec<(String, usize)> = Vec::new();
    // (시각, +1 시작 / -1 끝)
    let mut edges: Vec<(DateTime<Utc>, i32)> = Vec::new();
    walk(&session.children, 1, &mut |n, depth| {
        st.agents += 1;
        st.max_depth = st.max_depth.max(depth);
        let m = n.model.as_deref().map_or("?", short_model).to_owned();
        match models.iter_mut().find(|(name, _)| *name == m) {
            Some((_, c)) => *c += 1,
            None => models.push((m, 1)),
        }
        match status_symbol(n) {
            '●' => st.running += 1,
            '✓' => st.done += 1,
            '○' => st.ended += 1,
            _ => st.unknown += 1,
        }
        if let Some((s, e)) = interval(n, now) {
            edges.push((s, 1));
            edges.push((e, -1));
        }
    });
    // 같은 시각이면 끝(-1)을 먼저 처리해 맞닿은 구간을 겹친 것으로 세지 않는다
    edges.sort();
    let mut cur = 0i32;
    for (_, d) in edges {
        cur += d;
        st.max_concurrent = st.max_concurrent.max(cur as usize);
    }
    models.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    st.models = models;
    st
}

fn walk(nodes: &[Node], depth: usize, f: &mut impl FnMut(&Node, usize)) {
    for n in nodes {
        if n.kind == NodeKind::Subagent {
            f(n, depth);
        }
        walk(&n.children, depth + 1, f);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};

    fn t(sec: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 7, 10, 0, 0).unwrap() + Duration::seconds(sec)
    }

    fn sub(id: &str, model: &str, status: Status, s: i64, e: i64) -> Node {
        let mut n = Node::new(id, NodeKind::Subagent);
        n.model = Some(model.into());
        n.status = status;
        n.started_at = Some(t(s));
        n.last_active_at = Some(t(e));
        n
    }

    /// 세션(0~100) ─┬ a(haiku, 10~40) ── a1(haiku, 20~60, 실행 중)
    ///              └ b(sonnet, 40~50)
    fn session() -> Node {
        let mut s = Node::new("s", NodeKind::Session);
        s.status = Status::Running;
        s.started_at = Some(t(0));
        s.last_active_at = Some(t(100));
        let mut a = sub("a", "claude-haiku-5-5", Status::Done, 10, 40);
        a.children
            .push(sub("a1", "claude-haiku-5-5", Status::Running, 20, 25));
        s.children.push(a);
        s.children
            .push(sub("b", "claude-sonnet-5-5", Status::Ended, 40, 50));
        s
    }

    #[test]
    fn tokens_add_up_over_the_whole_subtree() {
        let mut s = session();
        s.tokens.output = 1;
        s.children[0].tokens.output = 10;
        s.children[0].children[0].tokens.output = 100;
        s.children[1].tokens.input = 5;
        assert_eq!(total_tokens(&s.children[0]).output, 110);
        let sum = session_stats(&s, t(60)).tokens;
        assert_eq!((sum.input, sum.output), (5, 111));
    }

    #[test]
    fn interval_runs_until_now_when_running() {
        let s = session();
        let a1 = &s.children[0].children[0];
        assert_eq!(interval(a1, t(60)), Some((t(20), t(60))));
        assert_eq!(interval(&s.children[1], t(60)), Some((t(40), t(50))));
    }

    #[test]
    fn time_range_covers_subagents_or_falls_back_to_session() {
        assert_eq!(time_range(&session(), t(60)), Some((t(10), t(60))));
        let mut lone = Node::new("x", NodeKind::Session);
        lone.started_at = Some(t(5));
        lone.last_active_at = Some(t(9));
        lone.status = Status::Ended;
        assert_eq!(time_range(&lone, t(60)), Some((t(5), t(9))));
    }

    #[test]
    fn bar_cells_maps_and_clamps() {
        let r = (t(0), t(100));
        assert_eq!(bar_cells(r, (t(0), t(100)), 10), Some((0, 10)));
        assert_eq!(bar_cells(r, (t(20), t(50)), 10), Some((2, 3)));
        // 아주 짧아도 한 칸
        assert_eq!(bar_cells(r, (t(55), t(55)), 10), Some((5, 1)));
        // 끝에 붙은 점도 범위 안
        assert_eq!(bar_cells(r, (t(100), t(100)), 10), Some((9, 1)));
        assert_eq!(bar_cells(r, (t(-50), t(-10)), 10), None);
        assert_eq!(bar_cells((t(5), t(5)), (t(5), t(5)), 4), Some((0, 4)));
        assert_eq!(bar_cells(r, (t(0), t(1)), 0), None);
    }

    #[test]
    fn stats_count_agents_concurrency_depth_models_status() {
        let st = session_stats(&session(), t(60));
        assert_eq!(st.agents, 3);
        // a(10~40)와 a1(20~60)이 겹치고, b(40~50)는 a가 끝나는 순간 시작 → 최대 2
        assert_eq!(st.max_concurrent, 2);
        assert_eq!(st.max_depth, 2);
        assert_eq!(st.models, vec![("haiku".into(), 2), ("sonnet".into(), 1)]);
        assert_eq!((st.running, st.done, st.ended, st.unknown), (1, 1, 1, 0));
    }

    #[test]
    fn stats_of_session_without_subagents_are_zero() {
        let s = Node::new("s", NodeKind::Session);
        assert_eq!(session_stats(&s, t(0)), SessionStats::default());
    }
}
