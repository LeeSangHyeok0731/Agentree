use std::cmp::Ordering;
use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum NodeKind {
    Session,
    Subagent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Status {
    Running,
    Done,
    Ended,
    Unknown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct TokenUsage {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_creation: u64,
}

impl TokenUsage {
    /// 이 응답을 만들 때 모델이 읽은 토큰, 즉 컨텍스트 크기.
    pub fn context(&self) -> u64 {
        self.input
            .saturating_add(self.cache_read)
            .saturating_add(self.cache_creation)
    }

    pub fn add(&mut self, other: &TokenUsage) {
        self.input = self.input.saturating_add(other.input);
        self.output = self.output.saturating_add(other.output);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
        self.cache_creation = self.cache_creation.saturating_add(other.cache_creation);
    }
}

/// 세션에 쓴 비용(서브에이전트 포함).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Cost {
    pub usd: f64,
    /// 빠진 비용이 있어 실제로는 더 많다
    pub partial: bool,
}

/// 훅 실행 결과별 횟수.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct HookCount {
    pub ok: u32,
    /// 오류로 끝났거나 시간 초과로 취소됨
    pub failed: u32,
    /// 훅이 동작을 막음
    pub blocked: u32,
}

/// 노드가 쓴 도구, MCP, 스킬, 훅의 횟수.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Activity {
    /// 내장 도구 이름 → 횟수 (MCP와 Skill 제외)
    pub tools: BTreeMap<String, u32>,
    /// MCP 서버 → 도구 → 횟수
    pub mcp: BTreeMap<String, BTreeMap<String, u32>>,
    /// 스킬 이름 → 횟수
    pub skills: BTreeMap<String, u32>,
    /// 훅 이벤트 → 결과별 횟수
    pub hooks: BTreeMap<String, HookCount>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    /// 여러 폴더를 함께 볼 때 세션이 속한 폴더. 폴더 하나만 볼 때와 서브에이전트는 `None`.
    pub project: Option<String>,
    pub model: Option<String>,
    pub model_history: Vec<String>,
    pub title: Option<String>,
    pub agent_type: Option<String>,
    pub description: Option<String>,
    pub status: Status,
    /// 실행 중인 세션이 사용자의 입력(다음 지시, 허락, 답)을 기다리는지. 서브에이전트는 항상 false.
    pub waiting: bool,
    pub started_at: Option<DateTime<Utc>>,
    pub last_active_at: Option<DateTime<Utc>>,
    pub tokens: TokenUsage,
    /// 마지막 응답 때의 컨텍스트 크기(토큰). 아직 응답이 없으면 `None`.
    pub context: Option<u64>,
    /// Claude Code가 세션을 끝낼 때 적은 비용. 적힌 적이 없으면 `None`.
    pub cost: Option<Cost>,
    /// 세션에서 만들거나 다룬 PR의 주소. 최근 것이 마지막.
    pub prs: Vec<String>,
    pub activity: Activity,
    pub orphan: bool,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(id: impl Into<String>, kind: NodeKind) -> Self {
        Node {
            id: id.into(),
            kind,
            project: None,
            model: None,
            model_history: Vec::new(),
            title: None,
            agent_type: None,
            description: None,
            status: Status::Unknown,
            waiting: false,
            started_at: None,
            last_active_at: None,
            tokens: TokenUsage::default(),
            context: None,
            cost: None,
            prs: Vec::new(),
            activity: Activity::default(),
            orphan: false,
            children: Vec::new(),
        }
    }

    /// children을 비운 복사본. 이벤트에 실어 보낼 때 쓴다.
    pub fn shallow(&self) -> Node {
        Node {
            id: self.id.clone(),
            kind: self.kind,
            project: self.project.clone(),
            model: self.model.clone(),
            model_history: self.model_history.clone(),
            title: self.title.clone(),
            agent_type: self.agent_type.clone(),
            description: self.description.clone(),
            status: self.status,
            waiting: self.waiting,
            started_at: self.started_at,
            last_active_at: self.last_active_at,
            tokens: self.tokens,
            context: self.context,
            cost: self.cost,
            prs: self.prs.clone(),
            activity: self.activity.clone(),
            orphan: self.orphan,
            children: Vec::new(),
        }
    }
}

/// 트리에서 `id` 노드를 찾는다.
pub fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.id == id {
            Some(n)
        } else {
            find(&n.children, id)
        }
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub sessions: Vec<Node>,
    pub warnings: usize,
}

/// 이벤트의 node는 항상 children이 비어 있다(shallow).
/// NodeAdded가 이미 있는 id로 오면 "이동"이다: 기존 노드를 떼어 내고 자식은 유지한 채 새 부모 아래에 붙인다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum Event {
    NodeAdded { parent: Option<String>, node: Node },
    NodeUpdated { node: Node },
    ParseWarning { count: usize },
}

/// 세션 정렬: 최신 시작이 먼저, 시작 시각 없는 것은 마지막, 같으면 id 순.
pub fn session_order(a: &Node, b: &Node) -> Ordering {
    (a.started_at.is_none(), std::cmp::Reverse(a.started_at))
        .cmp(&(b.started_at.is_none(), std::cmp::Reverse(b.started_at)))
        .then_with(|| a.id.cmp(&b.id))
}

/// 자식 정렬: 먼저 시작한 것이 먼저, 시작 시각 없는 것은 마지막, 같으면 id 순.
pub fn child_order(a: &Node, b: &Node) -> Ordering {
    (a.started_at.is_none(), a.started_at)
        .cmp(&(b.started_at.is_none(), b.started_at))
        .then_with(|| a.id.cmp(&b.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[expect(
        clippy::unnecessary_wraps,
        reason = "Option 필드에 바로 넣으려고 감싼다"
    )]
    fn at(min: u32) -> Option<DateTime<Utc>> {
        Some(Utc.with_ymd_and_hms(2026, 12, 3, 10, min, 0).unwrap())
    }

    #[test]
    fn token_add_saturates_instead_of_overflowing() {
        let mut t = TokenUsage {
            input: u64::MAX - 1,
            output: u64::MAX,
            cache_read: 5,
            cache_creation: u64::MAX,
        };
        t.add(&TokenUsage {
            input: 10,
            output: 1,
            cache_read: 6,
            cache_creation: 1,
        });
        assert_eq!(t.input, u64::MAX);
        assert_eq!(t.output, u64::MAX);
        assert_eq!(t.cache_read, 11);
        assert_eq!(t.cache_creation, u64::MAX);
    }

    fn node(id: &str, start: Option<DateTime<Utc>>) -> Node {
        let mut n = Node::new(id, NodeKind::Session);
        n.started_at = start;
        n
    }

    #[test]
    fn sessions_sort_newest_first_with_unknown_last() {
        let mut v = [node("a", at(1)), node("b", None), node("c", at(5))];
        v.sort_by(session_order);
        let ids: Vec<_> = v.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["c", "a", "b"]);
    }

    #[test]
    fn children_sort_oldest_first_with_unknown_last() {
        let mut v = [node("a", at(5)), node("b", None), node("c", at(1))];
        v.sort_by(child_order);
        let ids: Vec<_> = v.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["c", "a", "b"]);
    }

    #[test]
    fn shallow_drops_children() {
        let mut parent = node("p", at(1));
        parent.children.push(node("c", at(2)));
        let s = parent.shallow();
        assert!(s.children.is_empty());
        assert_eq!(s.id, "p");
    }
}
