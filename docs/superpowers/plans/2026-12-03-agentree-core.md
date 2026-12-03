# Agentree Core Implementation Plan (계획 1/3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Claude Code 기록 파일을 읽어 세션 → 서브에이전트 트리를 만들고, 실시간으로 변경 이벤트를 내보내는 Rust core 라이브러리와 이를 검증하는 `agentree --dump` / `--events` CLI를 만든다.

**Architecture:** Cargo 워크스페이스에 `agentree-core`(라이브러리)와 `agentree-tui`(바이너리 `agentree`)를 둔다. core는 줄 단위 파서(record) → 파일별 누적 상태(transcript, tail) → 폴더 단위 저장소(store) → 트리 구성(tree) → 스냅샷 비교(diff) → 파일 감시(watch) 순으로 쌓는다. 화면 코드는 core에 넣지 않는다.

**Tech Stack:** Rust 1.98 (edition은 `cargo new` 기본값), serde/serde_json, chrono, notify, dirs, thiserror, tempfile(테스트)

**Spec:** `docs/superpowers/specs/2026-12-03-agentree-design.md`

**이후 계획:** 계획 2 = TUI(ratatui), 계획 3 = 데스크톱 창(Tauri). 이 계획이 끝난 뒤 별도로 작성한다.

## Global Constraints

- 기록 위치: `~/.claude/projects/<인코딩된 폴더>/<세션ID>.jsonl`, 서브에이전트는 `<세션ID>/subagents/agent-<id>.jsonl` + `agent-<id>.meta.json`
- 폴더 매칭은 기록 줄의 `cwd` 필드로 한다. 인코딩된 폴더 이름을 경로로 되돌리지 않는다.
- 세션 활성 기준: 마지막 기록이 5분 이내 → Running, 아니면 Ended
- 서브에이전트가 30분 넘게 기록이 없고 완료 신호도 없으면 Unknown
- 세션 제목 대체값: 첫 사용자 메시지 첫 줄의 앞 40자
- 모르는 필드는 무시하고, JSON이 아닌 줄은 건너뛰고 경고 개수에 더한다. 절대 패닉하지 않는다.
- 감시 디바운스 100ms, 연속 쓰기 중 최대 지연 500ms, 시간 기반 상태 재계산 주기 2초
- 사용자의 실제 기록 내용을 fixture나 커밋에 넣지 않는다. fixture는 테스트 코드에서 생성한다.
- 작업 단위마다 커밋한다. 커밋 메시지 끝에 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`를 붙인다.

## File Structure

```
Cargo.toml                      워크스페이스
.gitignore
crates/core/Cargo.toml
crates/core/src/lib.rs          모듈 선언과 재노출
crates/core/src/model.rs        Node, Snapshot, Event 등 공개 타입과 정렬 규칙
crates/core/src/display.rs      화면 공통 표시 헬퍼 (모델 줄임명, 상태 기호, 시간 형식)
crates/core/src/record.rs       jsonl 한 줄 → LineFacts
crates/core/src/transcript.rs   LineFacts 누적 → 파일 하나의 상태
crates/core/src/tail.rs         파일에서 새로 추가된 완성 줄만 읽기
crates/core/src/meta.rs         meta.json 파싱
crates/core/src/locate.rs       기록 루트와 대상 폴더의 기록 디렉터리 찾기
crates/core/src/store.rs        기록 디렉터리 하나의 모든 파일 상태
crates/core/src/tree.rs         Store → Snapshot (부모 연결, 상태 판단)
crates/core/src/diff.rs         Snapshot 비교 → Event, Snapshot::apply
crates/core/src/watch.rs        notify 기반 실시간 감시
crates/core/src/testutil.rs     (테스트 전용) fixture 생성 헬퍼
crates/tui/Cargo.toml
crates/tui/src/main.rs          CLI 진입점 (--dump, --events)
crates/tui/src/dump.rs          Snapshot → 텍스트 트리
```

---

### Task 1: 워크스페이스, 공개 타입, 표시 헬퍼

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `crates/core/Cargo.toml`, `crates/core/src/lib.rs`, `crates/core/src/model.rs`, `crates/core/src/display.rs`

**Interfaces:**
- Produces:
  - `model::{NodeKind, Status, TokenUsage, Node, Snapshot, Event}`
  - `Node::new(id: impl Into<String>, kind: NodeKind) -> Node`, `Node::shallow(&self) -> Node` (children 비운 복사본)
  - `TokenUsage::add(&mut self, other: &TokenUsage)`
  - `model::session_order(&Node, &Node) -> Ordering` (started_at 내림차순, None 마지막, id 오름차순)
  - `model::child_order(&Node, &Node) -> Ordering` (started_at 오름차순, None 마지막, id 오름차순)
  - `display::{short_model(&str) -> &str, status_symbol(&Node) -> char, elapsed(&Node, DateTime<Utc>) -> Option<chrono::Duration>, format_duration(chrono::Duration) -> String}`

- [ ] **Step 1: 워크스페이스와 core 크레이트 생성**

`Cargo.toml`:
```toml
[workspace]
resolver = "2"
members = ["crates/*"]
```

`.gitignore`:
```
/target
```

Run:
```bash
cargo new --lib crates/core --name agentree-core --vcs none
cargo add -p agentree-core chrono -F serde
cargo add -p agentree-core serde -F derive
```

- [ ] **Step 2: model.rs 작성**

`crates/core/src/model.rs`:
```rust
use std::cmp::Ordering;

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
    pub fn add(&mut self, other: &TokenUsage) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_creation += other.cache_creation;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: NodeKind,
    pub model: Option<String>,
    pub model_history: Vec<String>,
    pub title: Option<String>,
    pub agent_type: Option<String>,
    pub description: Option<String>,
    pub status: Status,
    pub started_at: Option<DateTime<Utc>>,
    pub last_active_at: Option<DateTime<Utc>>,
    pub tokens: TokenUsage,
    pub orphan: bool,
    pub children: Vec<Node>,
}

impl Node {
    pub fn new(id: impl Into<String>, kind: NodeKind) -> Self {
        Node {
            id: id.into(),
            kind,
            model: None,
            model_history: Vec::new(),
            title: None,
            agent_type: None,
            description: None,
            status: Status::Unknown,
            started_at: None,
            last_active_at: None,
            tokens: TokenUsage::default(),
            orphan: false,
            children: Vec::new(),
        }
    }

    /// children을 비운 복사본. 이벤트에 실어 보낼 때 쓴다.
    pub fn shallow(&self) -> Node {
        Node {
            id: self.id.clone(),
            kind: self.kind,
            model: self.model.clone(),
            model_history: self.model_history.clone(),
            title: self.title.clone(),
            agent_type: self.agent_type.clone(),
            description: self.description.clone(),
            status: self.status,
            started_at: self.started_at,
            last_active_at: self.last_active_at,
            tokens: self.tokens,
            orphan: self.orphan,
            children: Vec::new(),
        }
    }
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

    fn at(min: u32) -> Option<DateTime<Utc>> {
        Some(Utc.with_ymd_and_hms(2026, 12, 3, 10, min, 0).unwrap())
    }

    fn node(id: &str, start: Option<DateTime<Utc>>) -> Node {
        let mut n = Node::new(id, NodeKind::Session);
        n.started_at = start;
        n
    }

    #[test]
    fn sessions_sort_newest_first_with_unknown_last() {
        let mut v = vec![node("a", at(1)), node("b", None), node("c", at(5))];
        v.sort_by(session_order);
        let ids: Vec<_> = v.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["c", "a", "b"]);
    }

    #[test]
    fn children_sort_oldest_first_with_unknown_last() {
        let mut v = vec![node("a", at(5)), node("b", None), node("c", at(1))];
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
```

- [ ] **Step 3: display.rs 작성**

`crates/core/src/display.rs`:
```rust
use chrono::{DateTime, Duration, Utc};

use crate::model::{Node, Status};

/// "claude-opus-5-5" → "opus". 알파벳이 들어간 첫 조각을 쓴다.
pub fn short_model(model: &str) -> &str {
    let m = model.strip_prefix("claude-").unwrap_or(model);
    m.split('-')
        .find(|s| s.chars().any(char::is_alphabetic))
        .unwrap_or(m)
}

/// ● 실행 중, ✓ 완료, ○ 종료, ? 알 수 없음 또는 부모 불명
pub fn status_symbol(node: &Node) -> char {
    if node.orphan {
        return '?';
    }
    match node.status {
        Status::Running => '●',
        Status::Done => '✓',
        Status::Ended => '○',
        Status::Unknown => '?',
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NodeKind;
    use chrono::TimeZone;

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
        assert_eq!(elapsed(&n, t0 + Duration::hours(1)), Some(Duration::seconds(103)));
        n.status = Status::Running;
        assert_eq!(elapsed(&n, t0 + Duration::seconds(200)), Some(Duration::seconds(200)));
    }

    #[test]
    fn durations_format() {
        assert_eq!(format_duration(Duration::seconds(103)), "1m 43s");
        assert_eq!(format_duration(Duration::seconds(7500)), "2h 05m");
        assert_eq!(format_duration(Duration::seconds(-5)), "0m 00s");
    }
}
```

- [ ] **Step 4: lib.rs 작성**

`crates/core/src/lib.rs` (cargo new가 만든 내용을 모두 교체):
```rust
pub mod display;
pub mod model;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 5: 테스트 실행**

Run: `cargo test -p agentree-core`
Expected: 7 tests PASS

- [ ] **Step 6: 커밋**

```bash
git add Cargo.toml Cargo.lock .gitignore crates/core
git commit -m "feat(core): 워크스페이스와 공개 타입, 표시 헬퍼 추가"
```

---

### Task 2: jsonl 한 줄 파서 (record)

**Files:**
- Create: `crates/core/src/record.rs`
- Modify: `crates/core/src/lib.rs` (모듈 추가)

**Interfaces:**
- Consumes: `model::TokenUsage`
- Produces:
  - `record::LineFacts { timestamp: Option<DateTime<Utc>>, cwd: Option<String>, model: Option<String>, message_id: Option<String>, ai_title: Option<String>, user_text: Option<String>, agent_calls: Vec<String>, tool_results: Vec<String>, usage: Option<TokenUsage> }`
  - `record::parse_line(line: &str) -> Option<LineFacts>` (JSON 객체가 아니면 None)
  - `record::AGENT_TOOL_NAMES: &[&str] = &["Agent", "Task"]`

- [ ] **Step 1: 의존성 추가**

Run: `cargo add -p agentree-core serde_json`

- [ ] **Step 2: 실패하는 테스트 작성**

`crates/core/src/record.rs`:
```rust
use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::model::TokenUsage;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assistant_line_gives_model_usage_and_agent_calls() {
        let line = r#"{"type":"assistant","cwd":"C:\\proj","timestamp":"2026-12-03T03:08:43.608Z",
            "message":{"id":"msg_1","model":"claude-opus-5-5","content":[
                {"type":"text","text":"hi"},
                {"type":"tool_use","id":"toolu_A","name":"Agent","input":{}},
                {"type":"tool_use","id":"toolu_B","name":"Bash","input":{}}],
            "usage":{"input_tokens":3,"output_tokens":4,"cache_read_input_tokens":5,"cache_creation_input_tokens":6}}}"#
            .replace('\n', "");
        let f = parse_line(&line).unwrap();
        assert_eq!(f.model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(f.message_id.as_deref(), Some("msg_1"));
        assert_eq!(f.cwd.as_deref(), Some("C:\\proj"));
        assert_eq!(f.agent_calls, vec!["toolu_A".to_string()]);
        assert_eq!(
            f.usage,
            Some(TokenUsage { input: 3, output: 4, cache_read: 5, cache_creation: 6 })
        );
        assert_eq!(f.timestamp.unwrap().to_rfc3339(), "2026-12-03T03:08:43.608+00:00");
    }

    #[test]
    fn synthetic_model_is_ignored() {
        let f = parse_line(r#"{"type":"assistant","message":{"model":"<synthetic>","content":[]}}"#).unwrap();
        assert_eq!(f.model, None);
    }

    #[test]
    fn user_string_content_is_user_text() {
        let f = parse_line(r#"{"type":"user","message":{"role":"user","content":"로그인 기능 만들어줘"}}"#).unwrap();
        assert_eq!(f.user_text.as_deref(), Some("로그인 기능 만들어줘"));
    }

    #[test]
    fn user_tool_result_is_collected() {
        let f = parse_line(
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"toolu_A","content":"x"}]}}"#,
        )
        .unwrap();
        assert_eq!(f.tool_results, vec!["toolu_A".to_string()]);
        assert_eq!(f.user_text, None);
    }

    #[test]
    fn ai_title_line() {
        let f = parse_line(r#"{"type":"ai-title","aiTitle":"설계 브레인스토밍","sessionId":"s"}"#).unwrap();
        assert_eq!(f.ai_title.as_deref(), Some("설계 브레인스토밍"));
    }

    #[test]
    fn unknown_type_and_fields_are_fine() {
        let f = parse_line(r#"{"type":"mode","mode":"normal","whatever":[1,2]}"#).unwrap();
        assert_eq!(f, LineFacts::default());
    }

    #[test]
    fn broken_line_is_none() {
        assert!(parse_line(r#"{"type":"assistant","mess"#).is_none());
        assert!(parse_line("[1,2,3]").is_none());
    }
}
```

`crates/core/src/lib.rs`에 `pub mod record;` 추가 (알파벳 순서 유지):
```rust
pub mod display;
pub mod model;
pub mod record;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 3: 실패 확인**

Run: `cargo test -p agentree-core record`
Expected: 컴파일 실패 — `cannot find function parse_line`, `cannot find type LineFacts`

- [ ] **Step 4: 구현**

`crates/core/src/record.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// Agent(서브에이전트 실행) 도구의 이름. 예전 버전은 "Task"였다.
pub const AGENT_TOOL_NAMES: &[&str] = &["Agent", "Task"];

/// jsonl 한 줄에서 Agentree가 필요한 사실만 뽑은 것.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LineFacts {
    pub timestamp: Option<DateTime<Utc>>,
    pub cwd: Option<String>,
    pub model: Option<String>,
    pub message_id: Option<String>,
    pub ai_title: Option<String>,
    pub user_text: Option<String>,
    pub agent_calls: Vec<String>,
    pub tool_results: Vec<String>,
    pub usage: Option<TokenUsage>,
}

pub fn parse_line(line: &str) -> Option<LineFacts> {
    let v: Value = serde_json::from_str(line).ok()?;
    if !v.is_object() {
        return None;
    }
    let mut f = LineFacts {
        timestamp: v
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc)),
        cwd: str_field(&v, "cwd"),
        ..LineFacts::default()
    };
    match v.get("type").and_then(Value::as_str) {
        Some("ai-title") => f.ai_title = str_field(&v, "aiTitle"),
        Some("assistant") => parse_assistant(&v, &mut f),
        Some("user") => parse_user(&v, &mut f),
        _ => {}
    }
    Some(f)
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn parse_assistant(v: &Value, f: &mut LineFacts) {
    let Some(msg) = v.get("message") else { return };
    if let Some(m) = msg.get("model").and_then(Value::as_str) {
        // "<synthetic>" 같은 내부 표시는 모델이 아니다
        if !m.starts_with('<') {
            f.model = Some(m.to_owned());
        }
    }
    f.message_id = str_field(msg, "id");
    if let Some(u) = msg.get("usage") {
        let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
        f.usage = Some(TokenUsage {
            input: n("input_tokens"),
            output: n("output_tokens"),
            cache_read: n("cache_read_input_tokens"),
            cache_creation: n("cache_creation_input_tokens"),
        });
    }
    if let Some(blocks) = msg.get("content").and_then(Value::as_array) {
        for b in blocks {
            let is_tool_use = b.get("type").and_then(Value::as_str) == Some("tool_use");
            let is_agent = b
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| AGENT_TOOL_NAMES.contains(&n));
            if is_tool_use && is_agent {
                if let Some(id) = b.get("id").and_then(Value::as_str) {
                    f.agent_calls.push(id.to_owned());
                }
            }
        }
    }
}

fn parse_user(v: &Value, f: &mut LineFacts) {
    match v.pointer("/message/content") {
        Some(Value::String(s)) => f.user_text = Some(s.clone()),
        Some(Value::Array(blocks)) => {
            for b in blocks {
                match b.get("type").and_then(Value::as_str) {
                    Some("tool_result") => {
                        if let Some(id) = b.get("tool_use_id").and_then(Value::as_str) {
                            f.tool_results.push(id.to_owned());
                        }
                    }
                    Some("text") if f.user_text.is_none() => {
                        f.user_text = str_field(b, "text");
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}
```

- [ ] **Step 5: 통과 확인**

Run: `cargo test -p agentree-core record`
Expected: 7 tests PASS

- [ ] **Step 6: 커밋**

```bash
git add crates/core Cargo.lock
git commit -m "feat(core): jsonl 한 줄 파서 추가"
```

---

### Task 3: 파일 누적 상태(transcript)와 증분 읽기(tail)

**Files:**
- Create: `crates/core/src/transcript.rs`, `crates/core/src/tail.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `record::LineFacts`, `model::TokenUsage`
- Produces:
  - `transcript::Transcript { pub cwd, pub model_history: Vec<String>, pub ai_title, pub first_prompt, pub started_at, pub last_active_at, pub agent_calls: Vec<String>, pub tool_results: HashSet<String>, pub tokens: TokenUsage, .. }` (`Default`, `Clone`)
  - `Transcript::apply(&mut self, f: LineFacts)`, `Transcript::model(&self) -> Option<&str>`, `Transcript::title(&self) -> Option<String>`
  - `transcript::TITLE_MAX_CHARS: usize = 40`
  - `tail::Tail::new(path: impl Into<PathBuf>) -> Tail`, `Tail::read_new_lines(&mut self) -> io::Result<ReadResult>`
  - `tail::ReadResult { pub reset: bool, pub lines: Vec<String> }` (reset = 파일이 줄어들어 처음부터 다시 읽음)

- [ ] **Step 1: 개발 의존성 추가**

Run: `cargo add -p agentree-core --dev tempfile`

- [ ] **Step 2: transcript 실패 테스트 작성**

`crates/core/src/transcript.rs`:
```rust
use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::model::TokenUsage;
use crate::record::LineFacts;

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(min: u32) -> Option<DateTime<Utc>> {
        Some(Utc.with_ymd_and_hms(2026, 12, 3, 10, min, 0).unwrap())
    }

    fn assistant(min: u32, model: &str, msg: &str) -> LineFacts {
        LineFacts {
            timestamp: at(min),
            model: Some(model.into()),
            message_id: Some(msg.into()),
            usage: Some(TokenUsage { input: 10, output: 1, cache_read: 0, cache_creation: 0 }),
            ..LineFacts::default()
        }
    }

    #[test]
    fn tracks_time_range_and_model_history() {
        let mut t = Transcript::default();
        t.apply(assistant(3, "claude-opus-5-5", "m1"));
        t.apply(assistant(1, "claude-opus-5-5", "m2"));
        t.apply(assistant(7, "claude-sonnet-5-5", "m3"));
        t.apply(assistant(8, "claude-sonnet-5-5", "m4"));
        assert_eq!(t.started_at, at(1));
        assert_eq!(t.last_active_at, at(8));
        assert_eq!(t.model_history, vec!["claude-opus-5-5", "claude-sonnet-5-5"]);
        assert_eq!(t.model(), Some("claude-sonnet-5-5"));
    }

    #[test]
    fn usage_counted_once_per_message_id() {
        let mut t = Transcript::default();
        t.apply(assistant(1, "claude-opus-5-5", "m1"));
        t.apply(assistant(1, "claude-opus-5-5", "m1")); // 같은 메시지의 다른 블록
        t.apply(assistant(2, "claude-opus-5-5", "m2"));
        assert_eq!(t.tokens.input, 20);
    }

    #[test]
    fn title_prefers_ai_title_then_first_real_prompt() {
        let mut t = Transcript::default();
        t.apply(LineFacts { user_text: Some("<system-reminder>x</system-reminder>".into()), ..Default::default() });
        t.apply(LineFacts { user_text: Some("가".repeat(50) + "\n둘째 줄"), ..Default::default() });
        assert_eq!(t.title(), Some("가".repeat(TITLE_MAX_CHARS) + "…"));
        t.apply(LineFacts { ai_title: Some("세션 제목".into()), ..Default::default() });
        assert_eq!(t.title().as_deref(), Some("세션 제목"));
    }

    #[test]
    fn collects_calls_results_and_first_cwd() {
        let mut t = Transcript::default();
        t.apply(LineFacts { cwd: Some("C:\\a".into()), agent_calls: vec!["t1".into()], ..Default::default() });
        t.apply(LineFacts { cwd: Some("C:\\b".into()), tool_results: vec!["t1".into()], ..Default::default() });
        assert_eq!(t.cwd.as_deref(), Some("C:\\a"));
        assert_eq!(t.agent_calls, vec!["t1"]);
        assert!(t.tool_results.contains("t1"));
    }
}
```

`crates/core/src/lib.rs`:
```rust
pub mod display;
pub mod model;
pub mod record;
pub mod tail;
pub mod transcript;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 3: tail 실패 테스트 작성**

`crates/core/src/tail.rs`:
```rust
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn append(path: &std::path::Path, text: &str) {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    #[test]
    fn reads_only_new_complete_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "a\r\nb");
        let mut tail = Tail::new(&path);
        let r = tail.read_new_lines().unwrap();
        assert_eq!(r.lines, vec!["a"]);
        assert!(!r.reset);

        append(&path, "c\n\nd\n");
        let r = tail.read_new_lines().unwrap();
        assert_eq!(r.lines, vec!["bc", "d"]);

        let r = tail.read_new_lines().unwrap();
        assert!(r.lines.is_empty());
    }

    #[test]
    fn shrunk_file_is_read_again_from_start() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("s.jsonl");
        append(&path, "first line\nsecond line\n");
        let mut tail = Tail::new(&path);
        tail.read_new_lines().unwrap();

        std::fs::write(&path, "x\n").unwrap();
        let r = tail.read_new_lines().unwrap();
        assert!(r.reset);
        assert_eq!(r.lines, vec!["x"]);
    }

    #[test]
    fn missing_file_is_error() {
        let mut tail = Tail::new("does/not/exist.jsonl");
        assert!(tail.read_new_lines().is_err());
    }
}
```

- [ ] **Step 4: 실패 확인**

Run: `cargo test -p agentree-core transcript tail`
Expected: 컴파일 실패 — `Transcript`, `Tail`, `TITLE_MAX_CHARS` 없음

- [ ] **Step 5: transcript 구현**

`crates/core/src/transcript.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// 제목 대체값(첫 질문)의 최대 글자 수.
pub const TITLE_MAX_CHARS: usize = 40;

/// 기록 파일 하나(세션 또는 서브에이전트)에서 누적한 상태.
#[derive(Debug, Default, Clone)]
pub struct Transcript {
    pub cwd: Option<String>,
    pub model_history: Vec<String>,
    pub ai_title: Option<String>,
    pub first_prompt: Option<String>,
    pub started_at: Option<DateTime<Utc>>,
    pub last_active_at: Option<DateTime<Utc>>,
    pub agent_calls: Vec<String>,
    pub tool_results: HashSet<String>,
    pub tokens: TokenUsage,
    counted_messages: HashSet<String>,
}

impl Transcript {
    pub fn apply(&mut self, f: LineFacts) {
        if self.cwd.is_none() {
            self.cwd = f.cwd;
        }
        if let Some(ts) = f.timestamp {
            if self.started_at.is_none_or(|s| ts < s) {
                self.started_at = Some(ts);
            }
            if self.last_active_at.is_none_or(|l| ts > l) {
                self.last_active_at = Some(ts);
            }
        }
        if let Some(m) = f.model {
            if self.model_history.last() != Some(&m) {
                self.model_history.push(m);
            }
        }
        if f.ai_title.is_some() {
            self.ai_title = f.ai_title;
        }
        if self.first_prompt.is_none() {
            if let Some(text) = f.user_text {
                let t = text.trim();
                // <system-reminder>, <command-name> 같은 내부 메시지는 질문이 아니다
                if !t.is_empty() && !t.starts_with('<') {
                    self.first_prompt = Some(t.to_owned());
                }
            }
        }
        self.agent_calls.extend(f.agent_calls);
        self.tool_results.extend(f.tool_results);
        if let Some(u) = f.usage {
            // 한 응답이 여러 줄(블록별)로 기록되므로 메시지 id당 한 번만 센다
            let fresh = match f.message_id {
                Some(id) => self.counted_messages.insert(id),
                None => true,
            };
            if fresh {
                self.tokens.add(&u);
            }
        }
    }

    pub fn model(&self) -> Option<&str> {
        self.model_history.last().map(String::as_str)
    }

    pub fn title(&self) -> Option<String> {
        self.ai_title
            .clone()
            .or_else(|| self.first_prompt.as_deref().map(|p| truncate_first_line(p, TITLE_MAX_CHARS)))
    }
}

fn truncate_first_line(s: &str, max: usize) -> String {
    let line = s.lines().next().unwrap_or("");
    if line.chars().count() <= max {
        line.to_owned()
    } else {
        line.chars().take(max).collect::<String>() + "…"
    }
}
```

- [ ] **Step 6: tail 구현**

`crates/core/src/tail.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// 파일에서 이미 읽은 위치를 기억하고, 새로 추가된 완성 줄만 돌려준다.
#[derive(Debug)]
pub struct Tail {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
}

#[derive(Debug, Default, PartialEq)]
pub struct ReadResult {
    /// 파일이 줄어들어 처음부터 다시 읽었다. 호출자는 누적 상태를 초기화해야 한다.
    pub reset: bool,
    pub lines: Vec<String>,
}

impl Tail {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Tail { path: path.into(), offset: 0, partial: Vec::new() }
    }

    pub fn read_new_lines(&mut self) -> io::Result<ReadResult> {
        let mut file = File::open(&self.path)?;
        let len = file.metadata()?.len();
        let mut result = ReadResult::default();
        if len < self.offset {
            self.offset = 0;
            self.partial.clear();
            result.reset = true;
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut buf = Vec::new();
        file.read_to_end(&mut buf)?;
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);

        // 줄바꿈으로 끝난 줄만 꺼내고, 나머지(쓰는 중인 줄)는 다음 읽기로 남긴다
        while let Some(pos) = self.partial.iter().position(|&b| b == b'\n') {
            let raw: Vec<u8> = self.partial.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&raw);
            let line = line.trim_end_matches(['\r', '\n']);
            if !line.is_empty() {
                result.lines.push(line.to_owned());
            }
        }
        Ok(result)
    }
}
```

- [ ] **Step 7: 통과 확인**

Run: `cargo test -p agentree-core`
Expected: 이전 테스트 포함 모두 PASS (transcript 4, tail 3 추가)

- [ ] **Step 8: 커밋**

```bash
git add crates/core Cargo.lock
git commit -m "feat(core): 기록 누적 상태와 증분 읽기 추가"
```

---

### Task 4: meta.json 파싱과 기록 디렉터리 찾기

**Files:**
- Create: `crates/core/src/meta.rs`, `crates/core/src/locate.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `record::parse_line`
- Produces:
  - `meta::SubagentMeta { agent_type, description, model, tool_use_id: Option<String>, spawn_depth: Option<u32>, request_shape: Option<String>, finished: Option<bool> }`
  - `SubagentMeta::parse(text: &str) -> Option<SubagentMeta>`, `SubagentMeta::is_background(&self) -> bool`
  - `locate::default_projects_root() -> Option<PathBuf>`
  - `locate::normalize_path(p: &str) -> String`
  - `locate::session_cwd(jsonl: &Path) -> Option<String>`
  - `locate::find_log_dir(root: &Path, project_dir: &Path) -> Option<PathBuf>`

- [ ] **Step 1: 의존성 추가**

Run: `cargo add -p agentree-core dirs`

- [ ] **Step 2: 실패 테스트 작성**

`crates/core/src/meta.rs`:
```rust
use serde::Deserialize;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_fields_and_ignores_unknown() {
        let m = SubagentMeta::parse(
            r#"{"agentType":"web-fetch","isBuiltIn":true,"description":"Fetch docs","toolUseId":"toolu_1",
                "spawnDepth":1,"requestShape":"foreground","model":"claude-haiku-5-5","finished":true,"newField":{"x":1}}"#,
        )
        .unwrap();
        assert_eq!(m.agent_type.as_deref(), Some("web-fetch"));
        assert_eq!(m.description.as_deref(), Some("Fetch docs"));
        assert_eq!(m.tool_use_id.as_deref(), Some("toolu_1"));
        assert_eq!(m.model.as_deref(), Some("claude-haiku-5-5"));
        assert_eq!(m.spawn_depth, Some(1));
        assert_eq!(m.finished, Some(true));
        assert!(!m.is_background());
    }

    #[test]
    fn missing_fields_are_none() {
        let m = SubagentMeta::parse(r#"{"agentType":"reviewer","requestShape":"background"}"#).unwrap();
        assert_eq!(m.model, None);
        assert_eq!(m.finished, None);
        assert!(m.is_background());
    }

    #[test]
    fn broken_meta_is_none() {
        assert!(SubagentMeta::parse(r#"{"agentType":"#).is_none());
    }
}
```

`crates/core/src/locate.rs`:
```rust
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use crate::record::parse_line;

#[cfg(test)]
mod tests {
    use super::*;

    fn write_session(dir: &Path, name: &str, cwd: &str) {
        std::fs::create_dir_all(dir).unwrap();
        let first = r#"{"type":"mode","mode":"normal"}"#;
        let second = serde_json::json!({"type":"user","cwd":cwd,"message":{"content":"hi"}}).to_string();
        std::fs::write(dir.join(name), format!("{first}\n{second}\n")).unwrap();
    }

    #[test]
    fn normalize_unifies_separators_and_trailing_slash() {
        assert_eq!(normalize_path("C:\\Users\\me\\proj\\"), normalize_path("C:/Users/me/proj"));
        if cfg!(windows) {
            assert_eq!(normalize_path("C:\\Users\\ME"), "c:/users/me");
        }
    }

    #[test]
    fn finds_log_dir_by_cwd_not_by_folder_name() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        write_session(&root.join("C--a-b"), "s1.jsonl", "C:\\a\\b");
        write_session(&root.join("C--a-b-c"), "s2.jsonl", "C:\\a-b\\c");
        assert_eq!(find_log_dir(root, Path::new("C:\\a-b\\c")), Some(root.join("C--a-b-c")));
        assert_eq!(find_log_dir(root, Path::new("C:/a/b/")), Some(root.join("C--a-b")));
        assert_eq!(find_log_dir(root, Path::new("C:\\zzz")), None);
    }

    #[test]
    fn session_cwd_skips_lines_without_cwd() {
        let tmp = tempfile::tempdir().unwrap();
        write_session(tmp.path(), "s.jsonl", "C:\\proj");
        assert_eq!(session_cwd(&tmp.path().join("s.jsonl")).as_deref(), Some("C:\\proj"));
    }
}
```

`crates/core/src/lib.rs`:
```rust
pub mod display;
pub mod locate;
pub mod meta;
pub mod model;
pub mod record;
pub mod tail;
pub mod transcript;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 3: 실패 확인**

Run: `cargo test -p agentree-core meta locate`
Expected: 컴파일 실패 — `SubagentMeta`, `find_log_dir` 등 없음

- [ ] **Step 4: meta 구현**

`crates/core/src/meta.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// subagents/agent-<id>.meta.json 의 필요한 필드. 모르는 필드는 무시한다.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SubagentMeta {
    pub agent_type: Option<String>,
    pub description: Option<String>,
    pub model: Option<String>,
    pub tool_use_id: Option<String>,
    pub spawn_depth: Option<u32>,
    pub request_shape: Option<String>,
    pub finished: Option<bool>,
}

impl SubagentMeta {
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// 백그라운드 실행은 부모에게 결과가 곧바로 돌아오므로 tool_result가 완료 신호가 아니다.
    pub fn is_background(&self) -> bool {
        self.request_shape.as_deref() == Some("background")
    }
}
```

- [ ] **Step 5: locate 구현**

`crates/core/src/locate.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// cwd를 찾을 때 세션 파일 앞에서 읽어 볼 최대 줄 수.
const CWD_SCAN_LINES: usize = 200;

/// `~/.claude/projects`
pub fn default_projects_root() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join(".claude").join("projects"))
}

/// 비교용 경로 문자열: 구분자를 `/`로, 끝의 `/` 제거, Windows에서는 소문자.
pub fn normalize_path(p: &str) -> String {
    let s = p.replace('\\', "/");
    let s = s.trim_end_matches('/');
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_owned()
    }
}

/// 세션 기록에서 처음 나오는 cwd 값.
pub fn session_cwd(jsonl: &Path) -> Option<String> {
    let file = File::open(jsonl).ok()?;
    BufReader::new(file)
        .lines()
        .take(CWD_SCAN_LINES)
        .map_while(Result::ok)
        .find_map(|l| parse_line(&l).and_then(|f| f.cwd))
}

/// projects 루트 아래에서 cwd가 project_dir와 같은 기록 디렉터리를 찾는다.
/// 디렉터리마다 cwd가 확인되는 첫 세션 파일 하나로 판단한다.
pub fn find_log_dir(root: &Path, project_dir: &Path) -> Option<PathBuf> {
    let target = normalize_path(&project_dir.to_string_lossy());
    let entries = std::fs::read_dir(root).ok()?;
    for dir in entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let Ok(files) = std::fs::read_dir(&dir) else { continue };
        for file in files.flatten().map(|e| e.path()) {
            if file.extension().is_some_and(|e| e == "jsonl") {
                if let Some(cwd) = session_cwd(&file) {
                    if normalize_path(&cwd) == target {
                        return Some(dir);
                    }
                    break;
                }
            }
        }
    }
    None
}
```

`serde_json`은 locate 테스트에서도 쓰이며 이미 의존성에 있다.

- [ ] **Step 6: 통과 확인**

Run: `cargo test -p agentree-core`
Expected: 모두 PASS (meta 3, locate 3 추가)

- [ ] **Step 7: 커밋**

```bash
git add crates/core Cargo.lock
git commit -m "feat(core): meta 파싱과 기록 디렉터리 탐색 추가"
```

---

### Task 5: 기록 디렉터리 저장소(store)와 테스트 fixture

**Files:**
- Create: `crates/core/src/store.rs`, `crates/core/src/testutil.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `tail::Tail`, `transcript::Transcript`, `record::parse_line`, `meta::SubagentMeta`
- Produces:
  - `store::FileKind::{Session { session_id }, SubagentLog { session_id, agent_id }, SubagentMeta { session_id, agent_id }}`
  - `store::classify(log_dir: &Path, path: &Path) -> Option<FileKind>`
  - `store::LogState { pub transcript: Transcript, .. }`
  - `store::SubagentState { pub session_id: String, pub log: Option<LogState>, pub meta: Option<SubagentMeta> }`
  - `store::Store { pub sessions: BTreeMap<String, LogState>, pub subagents: BTreeMap<String, SubagentState>, pub warnings: usize, .. }`
  - `Store::new(log_dir: PathBuf)`, `Store::log_dir(&self) -> &Path`, `Store::scan(&mut self)`, `Store::touch(&mut self, path: &Path) -> bool`
  - (테스트 전용) `testutil::{Fixture, at, user_text, assistant, tool_result, ai_title, meta}`

- [ ] **Step 1: testutil 작성**

`crates/core/src/testutil.rs`:
```rust
//! 테스트용 가짜 기록 생성 도구. 실제 사용자 기록은 쓰지 않는다.
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, SecondsFormat, TimeZone, Utc};
use serde_json::json;
use tempfile::TempDir;

use crate::store::Store;

pub fn base() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
}

/// 기준 시각 + min분
pub fn at(min: i64) -> DateTime<Utc> {
    base() + Duration::minutes(min)
}

fn ts(min: i64) -> String {
    at(min).to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn user_text(cwd: &str, min: i64, text: &str) -> String {
    json!({"type":"user","cwd":cwd,"timestamp":ts(min),
           "message":{"role":"user","content":text}})
    .to_string()
}

/// agent_call이 있으면 Agent 도구 호출 블록을 넣는다.
pub fn assistant(cwd: &str, min: i64, model: &str, msg_id: &str, agent_call: Option<&str>) -> String {
    let mut content = vec![json!({"type":"text","text":"ok"})];
    if let Some(id) = agent_call {
        content.push(json!({"type":"tool_use","id":id,"name":"Agent","input":{}}));
    }
    json!({"type":"assistant","cwd":cwd,"timestamp":ts(min),
           "message":{"id":msg_id,"model":model,"role":"assistant","content":content,
                      "usage":{"input_tokens":10,"output_tokens":5,
                               "cache_read_input_tokens":0,"cache_creation_input_tokens":0}}})
    .to_string()
}

pub fn tool_result(cwd: &str, min: i64, tool_use_id: &str) -> String {
    json!({"type":"user","cwd":cwd,"timestamp":ts(min),
           "message":{"role":"user","content":[{"type":"tool_result","tool_use_id":tool_use_id,"content":"done"}]}})
    .to_string()
}

pub fn ai_title(title: &str) -> String {
    json!({"type":"ai-title","aiTitle":title}).to_string()
}

pub fn meta(tool_use_id: &str, model: Option<&str>, background: bool, finished: bool) -> String {
    let mut v = json!({"agentType":"web-fetch","description":"Fetch docs","toolUseId":tool_use_id,
                       "spawnDepth":1,"requestShape": if background {"background"} else {"foreground"},
                       "finished":finished});
    if let Some(m) = model {
        v["model"] = json!(m);
    }
    v.to_string()
}

/// 임시 폴더 안에 projects 루트, 기록 디렉터리 하나, 대상 프로젝트 폴더를 만든다.
pub struct Fixture {
    _tmp: TempDir,
    pub root: PathBuf,
    pub log_dir: PathBuf,
    pub project: PathBuf,
}

impl Fixture {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("projects");
        let log_dir = root.join("enc-proj");
        let project = tmp.path().join("proj");
        std::fs::create_dir_all(&log_dir).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        Fixture { _tmp: tmp, root, log_dir, project }
    }

    pub fn cwd(&self) -> String {
        self.project.to_string_lossy().into_owned()
    }

    pub fn session_path(&self, sid: &str) -> PathBuf {
        self.log_dir.join(format!("{sid}.jsonl"))
    }

    pub fn subagent_dir(&self, sid: &str) -> PathBuf {
        self.log_dir.join(sid).join("subagents")
    }

    pub fn append_session(&self, sid: &str, lines: &[String]) {
        append(&self.session_path(sid), lines);
    }

    pub fn append_subagent(&self, sid: &str, aid: &str, lines: &[String]) {
        append(&self.subagent_dir(sid).join(format!("agent-{aid}.jsonl")), lines);
    }

    pub fn write_meta(&self, sid: &str, aid: &str, meta: &str) {
        let dir = self.subagent_dir(sid);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("agent-{aid}.meta.json")), meta).unwrap();
    }

    pub fn store(&self) -> Store {
        let mut s = Store::new(self.log_dir.clone());
        s.scan();
        s
    }
}

fn append(path: &Path, lines: &[String]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap();
    for l in lines {
        writeln!(f, "{l}").unwrap();
    }
}
```

- [ ] **Step 2: store 실패 테스트 작성**

`crates/core/src/store.rs`:
```rust
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::meta::SubagentMeta;
use crate::record::parse_line;
use crate::tail::Tail;
use crate::transcript::Transcript;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn classify_paths() {
        let d = Path::new("/logs");
        assert_eq!(
            classify(d, &d.join("s1.jsonl")),
            Some(FileKind::Session { session_id: "s1".into() })
        );
        assert_eq!(
            classify(d, &d.join("s1").join("subagents").join("agent-a1.jsonl")),
            Some(FileKind::SubagentLog { session_id: "s1".into(), agent_id: "a1".into() })
        );
        assert_eq!(
            classify(d, &d.join("s1").join("subagents").join("agent-a1.meta.json")),
            Some(FileKind::SubagentMeta { session_id: "s1".into(), agent_id: "a1".into() })
        );
        assert_eq!(classify(d, &d.join("memory").join("x.md")), None);
        assert_eq!(classify(Path::new("/other"), &d.join("s1.jsonl")), None);
    }

    #[test]
    fn scan_reads_sessions_subagents_and_meta() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s1", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))]);
        fx.append_subagent("s1", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)]);
        fx.write_meta("s1", "a1", &meta("t1", Some("claude-haiku-5-5"), false, false));

        let store = fx.store();
        assert_eq!(store.sessions.len(), 1);
        assert_eq!(store.sessions["s1"].transcript.agent_calls, vec!["t1"]);
        let sub = &store.subagents["a1"];
        assert_eq!(sub.session_id, "s1");
        assert!(sub.log.is_some());
        assert_eq!(sub.meta.as_ref().unwrap().tool_use_id.as_deref(), Some("t1"));
        assert_eq!(store.warnings, 0);
    }

    #[test]
    fn touch_reads_appended_lines_and_counts_broken_ones() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s1", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        let mut store = fx.store();

        fx.append_session("s1", &["{not json".to_string(), assistant(&cwd, 2, "claude-sonnet-5-5", "m2", None)]);
        assert!(store.touch(&fx.session_path("s1")));
        let t = &store.sessions["s1"].transcript;
        assert_eq!(t.model(), Some("claude-sonnet-5-5"));
        assert_eq!(store.warnings, 1);
    }

    #[test]
    fn half_written_meta_keeps_previous_value() {
        let fx = Fixture::new();
        fx.write_meta("s1", "a1", &meta("t1", None, false, false));
        let mut store = fx.store();
        let path = fx.subagent_dir("s1").join("agent-a1.meta.json");
        std::fs::write(&path, "{\"agentTy").unwrap();
        store.touch(&path);
        assert_eq!(store.subagents["a1"].meta.as_ref().unwrap().tool_use_id.as_deref(), Some("t1"));
        assert_eq!(store.warnings, 0);
    }
}
```

`crates/core/src/lib.rs`:
```rust
pub mod display;
pub mod locate;
pub mod meta;
pub mod model;
pub mod record;
pub mod store;
pub mod tail;
pub mod transcript;

#[cfg(test)]
mod testutil;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 3: 실패 확인**

Run: `cargo test -p agentree-core store`
Expected: 컴파일 실패 — `Store`, `classify`, `FileKind` 없음

- [ ] **Step 4: 구현**

`crates/core/src/store.rs`의 `#[cfg(test)]` 위에 추가:
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileKind {
    Session { session_id: String },
    SubagentLog { session_id: String, agent_id: String },
    SubagentMeta { session_id: String, agent_id: String },
}

/// 기록 디렉터리 안의 경로가 무엇인지 판별한다. 관계없는 파일은 None.
pub fn classify(log_dir: &Path, path: &Path) -> Option<FileKind> {
    let rel = path.strip_prefix(log_dir).ok()?;
    let parts: Vec<&str> = rel
        .components()
        .map(|c| c.as_os_str().to_str())
        .collect::<Option<_>>()?;
    match parts.as_slice() {
        [file] => file
            .strip_suffix(".jsonl")
            .map(|sid| FileKind::Session { session_id: sid.to_owned() }),
        [sid, "subagents", file] => {
            let name = file.strip_prefix("agent-")?;
            let session_id = (*sid).to_owned();
            if let Some(aid) = name.strip_suffix(".meta.json") {
                Some(FileKind::SubagentMeta { session_id, agent_id: aid.to_owned() })
            } else {
                name.strip_suffix(".jsonl")
                    .map(|aid| FileKind::SubagentLog { session_id, agent_id: aid.to_owned() })
            }
        }
        _ => None,
    }
}

/// 기록 파일 하나의 읽기 위치와 누적 상태.
#[derive(Debug)]
pub struct LogState {
    tail: Tail,
    pub transcript: Transcript,
}

impl LogState {
    fn new(path: &Path) -> Self {
        LogState { tail: Tail::new(path), transcript: Transcript::default() }
    }

    /// 새 줄을 읽어 반영하고, 읽지 못한 줄 수를 돌려준다.
    /// 파일을 열 수 없으면(잠김, 삭제) 0을 돌려주고 다음 변경 때 다시 시도한다.
    fn refresh(&mut self) -> usize {
        let Ok(read) = self.tail.read_new_lines() else { return 0 };
        if read.reset {
            self.transcript = Transcript::default();
        }
        let mut bad = 0;
        for line in read.lines {
            match parse_line(&line) {
                Some(f) => self.transcript.apply(f),
                None => bad += 1,
            }
        }
        bad
    }
}

#[derive(Debug, Default)]
pub struct SubagentState {
    pub session_id: String,
    pub log: Option<LogState>,
    pub meta: Option<SubagentMeta>,
}

/// 기록 디렉터리 하나(= 작업 폴더 하나)의 모든 세션과 서브에이전트 상태.
#[derive(Debug)]
pub struct Store {
    log_dir: PathBuf,
    pub sessions: BTreeMap<String, LogState>,
    pub subagents: BTreeMap<String, SubagentState>,
    pub warnings: usize,
}

impl Store {
    pub fn new(log_dir: PathBuf) -> Self {
        Store { log_dir, sessions: BTreeMap::new(), subagents: BTreeMap::new(), warnings: 0 }
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    /// 디렉터리 안의 모든 관련 파일을 읽는다.
    pub fn scan(&mut self) {
        for path in list_files(&self.log_dir) {
            self.touch(&path);
        }
    }

    /// 파일 하나가 바뀌었을 때 호출한다. 관련 파일이면 true.
    pub fn touch(&mut self, path: &Path) -> bool {
        let Some(kind) = classify(&self.log_dir, path) else { return false };
        match kind {
            FileKind::Session { session_id } => {
                let st = self.sessions.entry(session_id).or_insert_with(|| LogState::new(path));
                self.warnings += st.refresh();
            }
            FileKind::SubagentLog { session_id, agent_id } => {
                let sub = self.subagents.entry(agent_id).or_insert_with(|| SubagentState {
                    session_id,
                    ..SubagentState::default()
                });
                let st = sub.log.get_or_insert_with(|| LogState::new(path));
                self.warnings += st.refresh();
            }
            FileKind::SubagentMeta { session_id, agent_id } => {
                let sub = self.subagents.entry(agent_id).or_insert_with(|| SubagentState {
                    session_id,
                    ..SubagentState::default()
                });
                // 쓰는 도중이라 깨진 meta는 무시하고 이전 값을 유지한다(다음 변경 때 다시 읽음)
                if let Some(m) = std::fs::read_to_string(path).ok().and_then(|t| SubagentMeta::parse(&t)) {
                    sub.meta = Some(m);
                }
            }
        }
        true
    }
}

/// 최상위 *.jsonl 과 <세션>/subagents/* 파일 목록.
fn list_files(log_dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(log_dir) else { return out };
    for p in entries.flatten().map(|e| e.path()) {
        if p.is_dir() {
            if let Ok(subs) = std::fs::read_dir(p.join("subagents")) {
                out.extend(subs.flatten().map(|e| e.path()));
            }
        } else {
            out.push(p);
        }
    }
    out
}
```

- [ ] **Step 5: 통과 확인**

Run: `cargo test -p agentree-core`
Expected: 모두 PASS (store 4 추가)

- [ ] **Step 6: 커밋**

```bash
git add crates/core
git commit -m "feat(core): 기록 디렉터리 저장소와 테스트 fixture 추가"
```

---

### Task 6: 트리 구성 (부모 연결과 상태 판단)

**Files:**
- Create: `crates/core/src/tree.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `store::{Store, SubagentState}`, `transcript::Transcript`, `model::*`
- Produces:
  - `tree::build(store: &Store, now: DateTime<Utc>) -> Snapshot`
  - `tree::SESSION_ACTIVE_SECS: i64 = 300`, `tree::SUBAGENT_STALE_SECS: i64 = 1800`

- [ ] **Step 1: 실패 테스트 작성**

`crates/core/src/tree.rs`:
```rust
use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};

use crate::model::{child_order, session_order, Node, NodeKind, Snapshot, Status};
use crate::store::{Store, SubagentState};
use crate::transcript::Transcript;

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
        fx.append_session("old", &[user_text(&cwd, 0, "첫 질문"), assistant(&cwd, 1, "claude-opus-5-5", "m1", None)]);
        fx.append_session("new", &[ai_title("새 세션"), assistant(&cwd, 10, "claude-sonnet-5-5", "m2", None)]);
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
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))]);
        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-opus-5-5", "m2", None)]);
        fx.write_meta("s", "a1", &meta("t1", Some("claude-haiku-5-5"), false, false));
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
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))]);
        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)]);
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        let snap = build(&fx.store(), at(2));
        assert_eq!(snap.sessions[0].children[0].model.as_deref(), Some("claude-haiku-5-5"));
    }

    #[test]
    fn nested_subagent_attached_under_its_parent_agent() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))]);
        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-sonnet-5-5", "m2", Some("t2"))]);
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        fx.append_subagent("s", "a2", &[assistant(&cwd, 2, "claude-haiku-5-5", "m3", None)]);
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
        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)]);
        fx.write_meta("s", "a1", &meta("t-missing", None, false, false));
        let snap = build(&fx.store(), at(2));
        assert!(snap.sessions[0].children[0].orphan);
    }

    #[test]
    fn parent_cycle_does_not_loop_or_lose_nodes() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", Some("tb"))]);
        fx.write_meta("s", "a1", &meta("ta", None, false, false));
        fx.append_subagent("s", "a2", &[assistant(&cwd, 2, "claude-haiku-5-5", "m3", Some("ta"))]);
        fx.write_meta("s", "a2", &meta("tb", None, false, false));
        let snap = build(&fx.store(), at(3));
        assert_eq!(count(&snap.sessions), 3);
    }

    #[test]
    fn subagent_status_rules() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[
            assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("fg-done")),
            assistant(&cwd, 0, "claude-opus-5-5", "m2", Some("fg-run")),
            assistant(&cwd, 0, "claude-opus-5-5", "m3", Some("bg-run")),
            assistant(&cwd, 0, "claude-opus-5-5", "m4", Some("bg-fin")),
            assistant(&cwd, 0, "claude-opus-5-5", "m5", Some("stale")),
            tool_result(&cwd, 5, "fg-done"),
            tool_result(&cwd, 5, "bg-run"),
        ]);
        let cases = [
            ("a-fg-done", "fg-done", false, false, 1),
            ("a-fg-run", "fg-run", false, false, 50),
            ("a-bg-run", "bg-run", true, false, 50),
            ("a-bg-fin", "bg-fin", true, true, 50),
            ("a-stale", "stale", false, false, 1),
        ];
        for (aid, tid, bg, fin, last_min) in cases {
            fx.append_subagent("s", aid, &[assistant(&cwd, last_min, "claude-haiku-5-5", aid, None)]);
            fx.write_meta("s", aid, &meta(tid, None, bg, fin));
        }
        let snap = build(&fx.store(), at(55));
        let status = |id: &str| snap.sessions[0].children.iter().find(|n| n.id == id).unwrap().status;
        assert_eq!(status("a-fg-done"), Status::Done);
        assert_eq!(status("a-fg-run"), Status::Running);
        assert_eq!(status("a-bg-run"), Status::Running); // 백그라운드는 tool_result로 끝나지 않는다
        assert_eq!(status("a-bg-fin"), Status::Done);
        assert_eq!(status("a-stale"), Status::Unknown); // 54분 동안 기록 없음
    }

    #[test]
    fn session_keeps_model_history() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[
            assistant(&cwd, 0, "claude-opus-5-5", "m1", None),
            assistant(&cwd, 1, "claude-sonnet-5-5", "m2", None),
        ]);
        let snap = build(&fx.store(), at(2));
        let s = &snap.sessions[0];
        assert_eq!(s.model.as_deref(), Some("claude-sonnet-5-5"));
        assert_eq!(s.model_history, vec!["claude-opus-5-5", "claude-sonnet-5-5"]);
        assert_eq!(s.tokens.input, 20);
    }
}
```

`crates/core/src/lib.rs`에 `pub mod tree;` 추가:
```rust
pub mod display;
pub mod locate;
pub mod meta;
pub mod model;
pub mod record;
pub mod store;
pub mod tail;
pub mod transcript;
pub mod tree;

#[cfg(test)]
mod testutil;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 2: 실패 확인**

Run: `cargo test -p agentree-core tree`
Expected: 컴파일 실패 — `build` 없음

- [ ] **Step 3: 구현**

`crates/core/src/tree.rs`의 `#[cfg(test)]` 위에 추가:
```rust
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
}

pub fn build(store: &Store, now: DateTime<Utc>) -> Snapshot {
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
            Some(p) => children.entry(p.to_owned()).or_default().push((aid.clone(), false)),
            None => children.entry(sub.session_id.clone()).or_default().push((aid.clone(), true)),
        }
    }

    let ctx = Ctx { store, children, results, now };
    let mut placed: HashSet<String> = HashSet::new();
    let mut sessions: Vec<Node> = store
        .sessions
        .iter()
        .map(|(sid, log)| {
            let mut node = session_node(sid, &log.transcript, now);
            node.children = build_subtree(&ctx, sid, &mut placed);
            node
        })
        .collect();

    // 순환 참조 등으로 세션에서 닿지 않은 서브에이전트는 자기 세션 아래에 부모 불명으로 붙인다
    let leftovers: Vec<&String> = store.subagents.keys().filter(|a| !placed.contains(*a)).collect();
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

    sessions.sort_by(session_order);
    Snapshot { sessions, warnings: store.warnings }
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
    n.model_history = t.model_history.clone();
    n.started_at = t.started_at;
    n.last_active_at = t.last_active_at;
    n.tokens = t.tokens;
}

fn session_node(id: &str, t: &Transcript, now: DateTime<Utc>) -> Node {
    let mut n = Node::new(id, NodeKind::Session);
    fill_from_transcript(&mut n, t);
    n.title = t.title();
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
        n.agent_type = m.agent_type.clone();
        n.description = m.description.clone();
        if let Some(model) = &m.model {
            n.model = Some(model.clone());
        }
    }
    n.orphan = orphan;
    n.status = subagent_status(sub, &ctx.results, ctx.now, n.last_active_at);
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
    let background = meta.is_some_and(|m| m.is_background());
    if answered && !background {
        return Status::Done;
    }
    match last_active {
        Some(l) if now - l > Duration::seconds(SUBAGENT_STALE_SECS) => Status::Unknown,
        _ => Status::Running,
    }
}
```

- [ ] **Step 4: 통과 확인**

Run: `cargo test -p agentree-core`
Expected: 모두 PASS (tree 8 추가)

- [ ] **Step 5: 커밋**

```bash
git add crates/core
git commit -m "feat(core): 기록에서 세션-서브에이전트 트리 구성"
```

---

### Task 7: 스냅샷 비교(diff)와 이벤트 적용(apply)

**Files:**
- Create: `crates/core/src/diff.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `model::{Event, Node, Snapshot, session_order, child_order}`, `tree::build` (테스트)
- Produces:
  - `diff::diff(old: &Snapshot, new: &Snapshot) -> Vec<Event>` (전위 순회 순서라 부모가 항상 먼저 나온다)
  - `Snapshot::apply(&mut self, event: &Event)` (불변식: `old.apply(diff(old,new))` 후 `old == new`)
  - 노드 삭제는 다루지 않는다(기록 파일은 지워지지 않는다고 본다)

- [ ] **Step 1: 실패 테스트 작성**

`crates/core/src/diff.rs`:
```rust
use std::collections::HashMap;

use crate::model::{child_order, session_order, Event, Node, Snapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use crate::tree::build;

    fn apply_all(mut snap: Snapshot, events: &[Event]) -> Snapshot {
        for e in events {
            snap.apply(e);
        }
        snap
    }

    #[test]
    fn no_change_no_events() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        let a = build(&fx.store(), at(1));
        assert!(diff(&a, &a).is_empty());
    }

    #[test]
    fn new_subagent_and_status_change_replay_to_same_snapshot() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))]);
        let mut store = fx.store();
        let old = build(&store, at(1));

        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)]);
        fx.write_meta("s", "a1", &meta("t1", None, false, false));
        fx.append_session("s", &[tool_result(&cwd, 2, "t1"), "{broken".to_string()]);
        store.touch(&fx.subagent_dir("s").join("agent-a1.jsonl"));
        store.touch(&fx.subagent_dir("s").join("agent-a1.meta.json"));
        store.touch(&fx.session_path("s"));
        let new = build(&store, at(3));

        let events = diff(&old, &new);
        assert!(events.iter().any(|e| matches!(e, Event::NodeAdded { parent: Some(p), node } if p == "s" && node.id == "a1")));
        assert!(events.iter().any(|e| matches!(e, Event::NodeUpdated { node } if node.id == "s")));
        assert!(events.iter().any(|e| matches!(e, Event::ParseWarning { count: 1 })));
        assert_eq!(apply_all(old, &events), new);
    }

    #[test]
    fn new_session_and_moved_orphan_replay_to_same_snapshot() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s1", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        fx.append_subagent("s1", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)]);
        fx.append_subagent("s1", "a2", &[assistant(&cwd, 2, "claude-haiku-5-5", "m3", None)]);
        fx.write_meta("s1", "a2", &meta("t2", None, false, false)); // a1의 호출이 아직 안 보임 → 부모 불명
        let mut store = fx.store();
        let old = build(&store, at(3));
        assert!(old.sessions[0].children.iter().any(|n| n.id == "a2" && n.orphan));

        fx.write_meta("s1", "a1", &meta("t-unknown", None, false, false));
        fx.append_subagent("s1", "a1", &[assistant(&cwd, 3, "claude-haiku-5-5", "m4", Some("t2"))]);
        fx.append_session("s2", &[assistant(&cwd, 5, "claude-sonnet-5-5", "m5", None)]);
        store.touch(&fx.subagent_dir("s1").join("agent-a1.meta.json"));
        store.touch(&fx.subagent_dir("s1").join("agent-a1.jsonl"));
        store.touch(&fx.session_path("s2"));
        let new = build(&store, at(6));
        assert!(new.sessions[1].children[0].children.iter().any(|n| n.id == "a2" && !n.orphan));

        let events = diff(&old, &new);
        assert_eq!(apply_all(old, &events), new);
        assert_eq!(new.sessions[0].id, "s2");
    }
}
```

`crates/core/src/lib.rs`에 `pub mod diff;` 추가:
```rust
pub mod diff;
pub mod display;
pub mod locate;
pub mod meta;
pub mod model;
pub mod record;
pub mod store;
pub mod tail;
pub mod transcript;
pub mod tree;

#[cfg(test)]
mod testutil;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
```

- [ ] **Step 2: 실패 확인**

Run: `cargo test -p agentree-core diff`
Expected: 컴파일 실패 — `diff`, `Snapshot::apply` 없음

- [ ] **Step 3: 구현**

`crates/core/src/diff.rs`의 `#[cfg(test)]` 위에 추가:
```rust
fn flatten<'a>(nodes: &'a [Node], parent: Option<&'a str>, out: &mut Vec<(Option<&'a str>, &'a Node)>) {
    for n in nodes {
        out.push((parent, n));
        flatten(&n.children, Some(&n.id), out);
    }
}

/// 두 스냅샷의 차이를 이벤트로 만든다. 전위 순회라 부모 이벤트가 자식보다 먼저 나온다.
pub fn diff(old: &Snapshot, new: &Snapshot) -> Vec<Event> {
    let mut old_flat = Vec::new();
    flatten(&old.sessions, None, &mut old_flat);
    let old_map: HashMap<&str, (Option<&str>, &Node)> =
        old_flat.into_iter().map(|(p, n)| (n.id.as_str(), (p, n))).collect();

    let mut new_flat = Vec::new();
    flatten(&new.sessions, None, &mut new_flat);

    let mut events = Vec::new();
    for (parent, node) in new_flat {
        match old_map.get(node.id.as_str()) {
            Some((old_parent, old_node)) if *old_parent == parent => {
                if old_node.shallow() != node.shallow() {
                    events.push(Event::NodeUpdated { node: node.shallow() });
                }
            }
            // 새 노드이거나 부모가 바뀐 노드(이동)
            _ => events.push(Event::NodeAdded {
                parent: parent.map(str::to_owned),
                node: node.shallow(),
            }),
        }
    }
    if old.warnings != new.warnings {
        events.push(Event::ParseWarning { count: new.warnings });
    }
    events
}

impl Snapshot {
    /// diff가 만든 이벤트를 반영한다. 화면 쪽은 이 함수로 자기 사본을 최신으로 유지한다.
    pub fn apply(&mut self, event: &Event) {
        match event {
            Event::NodeAdded { parent, node } => {
                let kept = remove(&mut self.sessions, &node.id).map(|n| n.children).unwrap_or_default();
                let mut node = node.clone();
                node.children = kept;
                match parent {
                    None => self.sessions.push(node),
                    Some(pid) => {
                        if let Some(p) = find_mut(&mut self.sessions, pid) {
                            p.children.push(node);
                        }
                    }
                }
            }
            Event::NodeUpdated { node } => {
                if let Some(n) = find_mut(&mut self.sessions, &node.id) {
                    let children = std::mem::take(&mut n.children);
                    *n = node.clone();
                    n.children = children;
                }
            }
            Event::ParseWarning { count } => self.warnings = *count,
        }
        self.sessions.sort_by(session_order);
        for s in &mut self.sessions {
            sort_children(s);
        }
    }
}

fn sort_children(n: &mut Node) {
    n.children.sort_by(child_order);
    for c in &mut n.children {
        sort_children(c);
    }
}

fn find_mut<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut Node> {
    for n in nodes {
        if n.id == id {
            return Some(n);
        }
        if let Some(found) = find_mut(&mut n.children, id) {
            return Some(found);
        }
    }
    None
}

fn remove(nodes: &mut Vec<Node>, id: &str) -> Option<Node> {
    if let Some(i) = nodes.iter().position(|n| n.id == id) {
        return Some(nodes.remove(i));
    }
    nodes.iter_mut().find_map(|n| remove(&mut n.children, id))
}
```

- [ ] **Step 4: 통과 확인**

Run: `cargo test -p agentree-core`
Expected: 모두 PASS (diff 3 추가)

- [ ] **Step 5: 커밋**

```bash
git add crates/core
git commit -m "feat(core): 스냅샷 비교 이벤트와 이벤트 적용 추가"
```

---

### Task 8: 실시간 감시(watch)

**Files:**
- Create: `crates/core/src/watch.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: `locate::{default_projects_root, find_log_dir, normalize_path, session_cwd}`, `store::Store`, `tree::build`, `diff::diff`
- Produces:
  - `watch::start(project_dir: &Path) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError>`
  - `watch::start_with_root(root: &Path, project_dir: &Path) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError>`
  - `watch::Watcher` (drop하면 감시 중지), `watch::WatchError::{NoHome, NoProjectsRoot(PathBuf), Notify(notify::Error)}`
  - lib.rs에서 `pub use watch::{start, start_with_root, WatchError, Watcher};`

- [ ] **Step 1: 의존성 추가**

Run:
```bash
cargo add -p agentree-core notify thiserror
```

- [ ] **Step 2: 실패 테스트 작성**

`crates/core/src/watch.rs`:
```rust
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use notify::{RecursiveMode, Watcher as _};

use crate::diff::diff;
use crate::locate;
use crate::model::{Event, NodeKind, Snapshot};
use crate::store::Store;
use crate::tree::build;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    const WAIT: Duration = Duration::from_secs(10);

    fn wait_for(rx: &Receiver<Event>, pred: impl Fn(&Event) -> bool) -> Event {
        let deadline = Instant::now() + WAIT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(left) {
                Ok(e) if pred(&e) => return e,
                Ok(_) => continue,
                Err(e) => panic!("기다리던 이벤트가 오지 않음: {e:?}"),
            }
        }
    }

    #[test]
    fn missing_root_is_error() {
        let tmp = tempfile::tempdir().unwrap();
        let err = start_with_root(&tmp.path().join("nope"), tmp.path()).err().unwrap();
        assert!(matches!(err, WatchError::NoProjectsRoot(_)));
    }

    #[test]
    fn initial_snapshot_then_new_subagent_event() {
        let fx = Fixture::new();
        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", Some("t1"))]);

        let (_w, snap, rx) = start_with_root(&fx.root, &fx.project).unwrap();
        assert_eq!(snap.sessions.len(), 1);

        fx.append_subagent("s", "a1", &[assistant(&cwd, 1, "claude-haiku-5-5", "m2", None)]);
        fx.write_meta("s", "a1", &meta("t1", None, false, false));

        wait_for(&rx, |e| matches!(e, Event::NodeAdded { node, .. } if node.id == "a1" && node.kind == NodeKind::Subagent));
    }

    #[test]
    fn picks_up_first_session_when_log_dir_did_not_exist() {
        let fx = Fixture::new();
        std::fs::remove_dir_all(&fx.log_dir).unwrap();
        let (_w, snap, rx) = start_with_root(&fx.root, &fx.project).unwrap();
        assert!(snap.sessions.is_empty());

        let cwd = fx.cwd();
        fx.append_session("s", &[assistant(&cwd, 0, "claude-opus-5-5", "m1", None)]);
        wait_for(&rx, |e| matches!(e, Event::NodeAdded { parent: None, node } if node.id == "s"));
    }
}
```

`crates/core/src/lib.rs`:
```rust
pub mod diff;
pub mod display;
pub mod locate;
pub mod meta;
pub mod model;
pub mod record;
pub mod store;
pub mod tail;
pub mod transcript;
pub mod tree;
pub mod watch;

#[cfg(test)]
mod testutil;

pub use model::{Event, Node, NodeKind, Snapshot, Status, TokenUsage};
pub use watch::{start, start_with_root, WatchError, Watcher};
```

- [ ] **Step 3: 실패 확인**

Run: `cargo test -p agentree-core watch`
Expected: 컴파일 실패 — `start_with_root`, `WatchError` 없음

- [ ] **Step 4: 구현**

`crates/core/src/watch.rs`의 `#[cfg(test)]` 위에 추가 (`NodeKind` import는 테스트에서만 쓰이므로 경고가 나면 `use crate::model::{Event, Snapshot};`로 줄이고 테스트 모듈에 `use crate::model::NodeKind;`를 둔다):
```rust
/// 이 시간 동안 새 파일 이벤트가 없으면 모은 변경을 처리한다.
pub const DEBOUNCE: Duration = Duration::from_millis(100);
/// 쓰기가 계속 이어져도 이 시간마다는 처리한다.
pub const MAX_BATCH_DELAY: Duration = Duration::from_millis(500);
/// 파일 변경이 없어도 시간 기반 상태(실행 중 → 종료)를 다시 계산하는 주기.
pub const TICK: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("홈 디렉터리를 찾을 수 없습니다")]
    NoHome,
    #[error("Claude Code 기록 폴더를 찾을 수 없습니다: {0}")]
    NoProjectsRoot(PathBuf),
    #[error("파일 감시를 시작할 수 없습니다: {0}")]
    Notify(#[from] notify::Error),
}

/// 살아 있는 동안 감시가 계속된다. drop하면 감시 스레드도 끝난다.
pub struct Watcher {
    _fs: notify::RecommendedWatcher,
}

/// `~/.claude/projects`를 기준으로 project_dir의 세션을 감시한다.
pub fn start(project_dir: &Path) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    let root = locate::default_projects_root().ok_or(WatchError::NoHome)?;
    start_with_root(&root, project_dir)
}

pub fn start_with_root(
    root: &Path,
    project_dir: &Path,
) -> Result<(Watcher, Snapshot, Receiver<Event>), WatchError> {
    if !root.is_dir() {
        return Err(WatchError::NoProjectsRoot(root.to_path_buf()));
    }
    let project_dir = std::path::absolute(project_dir).unwrap_or_else(|_| project_dir.to_path_buf());
    let store = locate::find_log_dir(root, &project_dir).map(|dir| {
        let mut s = Store::new(dir);
        s.scan();
        s
    });
    let snapshot = store.as_ref().map(|s| build(s, Utc::now())).unwrap_or_default();

    let (fs_tx, fs_rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut fs = notify::recommended_watcher(fs_tx)?;
    fs.watch(root, RecursiveMode::Recursive)?;

    let (tx, rx) = mpsc::channel();
    let target = locate::normalize_path(&project_dir.to_string_lossy());
    let initial = snapshot.clone();
    thread::spawn(move || worker(fs_rx, tx, store, initial, target));
    Ok((Watcher { _fs: fs }, snapshot, rx))
}

fn worker(
    fs_rx: Receiver<notify::Result<notify::Event>>,
    tx: Sender<Event>,
    mut store: Option<Store>,
    mut last: Snapshot,
    target: String,
) {
    let mut pending: Vec<PathBuf> = Vec::new();
    let mut batch_start = Instant::now();
    let mut last_tick = Instant::now();
    loop {
        match fs_rx.recv_timeout(DEBOUNCE) {
            Ok(Ok(ev)) => {
                if pending.is_empty() {
                    batch_start = Instant::now();
                }
                pending.extend(ev.paths);
                if batch_start.elapsed() < MAX_BATCH_DELAY {
                    continue;
                }
            }
            Ok(Err(_)) => continue,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if pending.is_empty() && last_tick.elapsed() < TICK {
            continue;
        }
        last_tick = Instant::now();

        pending.sort();
        pending.dedup();
        for path in pending.drain(..) {
            if store.is_none() && is_matching_session(&path, &target) {
                if let Some(dir) = path.parent() {
                    let mut s = Store::new(dir.to_path_buf());
                    s.scan();
                    store = Some(s);
                }
            }
            if let Some(s) = store.as_mut() {
                s.touch(&path);
            }
        }

        let Some(s) = store.as_ref() else { continue };
        let next = build(s, Utc::now());
        for e in diff(&last, &next) {
            if tx.send(e).is_err() {
                return; // 받는 쪽이 사라졌다
            }
        }
        last = next;
    }
}

/// 기록 디렉터리를 아직 못 찾았을 때: 새 세션 파일이 대상 폴더의 것인지 확인한다.
fn is_matching_session(path: &Path, target: &str) -> bool {
    let is_session_file = path.extension().is_some_and(|e| e == "jsonl")
        && !path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("agent-"));
    is_session_file
        && locate::session_cwd(path).is_some_and(|cwd| locate::normalize_path(&cwd) == target)
}
```

- [ ] **Step 5: 통과 확인**

Run: `cargo test -p agentree-core`
Expected: 모두 PASS (watch 3 추가). watch 테스트가 간헐적으로 실패하면 `WAIT`를 늘리기 전에 이벤트가 실제로 안 오는지(감시 경로 접두사 불일치 등) 먼저 확인한다.

- [ ] **Step 6: clippy 확인**

Run: `cargo clippy -p agentree-core --all-targets -- -D warnings`
Expected: 경고 없음. 경고가 있으면 고친다.

- [ ] **Step 7: 커밋**

```bash
git add crates/core Cargo.lock
git commit -m "feat(core): notify 기반 실시간 감시 추가"
```

---

### Task 9: CLI (`agentree --dump`, `--events`)와 실제 기록 검증

**Files:**
- Create: `crates/tui/Cargo.toml`, `crates/tui/src/main.rs`, `crates/tui/src/dump.rs`

**Interfaces:**
- Consumes: `agentree_core::{start, Snapshot, Node, NodeKind}`, `agentree_core::display::{short_model, status_symbol, elapsed, format_duration}`
- Produces:
  - 바이너리 `agentree [경로] [--dump | --events]`
  - `dump::render_dump(snapshot: &Snapshot, now: DateTime<Utc>) -> String`
  - `dump::EMPTY_MESSAGE: &str`

- [ ] **Step 1: 크레이트 생성**

Run:
```bash
cargo new --bin crates/tui --name agentree-tui --vcs none
cargo add -p agentree-tui agentree-core --path crates/core
cargo add -p agentree-tui chrono serde_json
```

`crates/tui/Cargo.toml`의 `[package]` 아래에 바이너리 이름 지정 추가:
```toml
[[bin]]
name = "agentree"
path = "src/main.rs"
```

- [ ] **Step 2: dump 실패 테스트 작성**

`crates/tui/src/dump.rs`:
```rust
use agentree_core::display::{elapsed, format_duration, short_model, status_symbol};
use agentree_core::{Node, NodeKind, Snapshot};
use chrono::{DateTime, Utc};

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
        a.children.push(sub("a2", "claude-haiku-5-5", Status::Done, 5));
        s.children.push(a);
        s.children.push(sub("a3", "claude-haiku-5-5", Status::Done, 61));
        let snap = Snapshot { sessions: vec![s], warnings: 2 };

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
        assert_eq!(render_dump(&Snapshot::default(), t0()), format!("{EMPTY_MESSAGE}\n"));
    }
}
```

`crates/tui/src/main.rs` (임시, Step 4에서 교체):
```rust
mod dump;

fn main() {}
```

- [ ] **Step 3: 실패 확인**

Run: `cargo test -p agentree-tui`
Expected: 컴파일 실패 — `render_dump`, `EMPTY_MESSAGE` 없음

- [ ] **Step 4: dump와 main 구현**

`crates/tui/src/dump.rs`의 `#[cfg(test)]` 위에 추가:
```rust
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
    let time = elapsed(n, now).map(format_duration).unwrap_or_else(|| "-".into());
    format!("{} [{model}] {label} ({time})", status_symbol(n))
}
```

`crates/tui/src/main.rs` 전체 교체:
```rust
mod dump;

use std::path::PathBuf;
use std::process::ExitCode;

use chrono::Utc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let events = args.iter().any(|a| a == "--events");
    let dump = args.iter().any(|a| a == "--dump");
    let path = match args.iter().find(|a| !a.starts_with("--")) {
        Some(p) => PathBuf::from(p),
        None => match std::env::current_dir() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("현재 폴더를 알 수 없습니다: {e}");
                return ExitCode::from(1);
            }
        },
    };

    let (watcher, snapshot, rx) = match agentree_core::start(&path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };

    print!("{}", dump::render_dump(&snapshot, Utc::now()));
    if events {
        // 실시간 이벤트를 JSON 한 줄씩 출력한다 (Ctrl+C로 종료)
        for ev in rx {
            match serde_json::to_string(&ev) {
                Ok(line) => println!("{line}"),
                Err(e) => eprintln!("이벤트 직렬화 실패: {e}"),
            }
        }
    } else if !dump {
        eprintln!("(TUI 화면은 다음 단계에서 구현됩니다. 지금은 --dump 결과를 보여줍니다.)");
    }
    drop(watcher);
    ExitCode::SUCCESS
}
```

- [ ] **Step 5: 통과 확인**

Run: `cargo test --workspace`
Expected: 모두 PASS (tui 2 추가)

- [ ] **Step 6: 실제 기록으로 검증**

Run: `cargo run -q -p agentree-tui -- --dump C:\Users\USER\Desktop\Agentree`
Expected: 이 세션이 `● [opus] ...`로 표시된다.

Run: 서브에이전트 기록이 있는 다른 프로젝트 폴더 하나(`~/.claude/projects/*/*/subagents/`가 있는 폴더의 cwd)에 대해 `--dump`를 실행한다.
Expected:
- 서브에이전트가 `?` 없이 세션 아래에 붙는다 (부모 연결 성공)
- 모델 이름이 `?`가 아니다 (meta에 모델이 없는 경우도 대화 기록에서 채워짐)
- `경고:` 줄이 없거나 매우 적다

검증 결과(부모 연결 성공 수 / 전체, 모델 미확인 수, 경고 수)를 숫자로만 기록한다. 실제 기록 내용(제목, 설명 등)은 커밋하거나 문서에 옮기지 않는다. 기대와 다르면 원인을 찾아 core를 고치고, 해당 상황을 재현하는 fixture 테스트를 먼저 추가한다.

Run: `cargo run -q -p agentree-tui -- --events C:\Users\USER\Desktop\Agentree`
Expected: 이 세션이 진행되는 동안 `{"type":"NodeUpdated",...}` 줄이 출력된다. Ctrl+C로 종료.

- [ ] **Step 7: clippy와 커밋**

Run: `cargo clippy --workspace --all-targets -- -D warnings`
Expected: 경고 없음

```bash
git add crates/tui Cargo.lock
git commit -m "feat(tui): --dump, --events CLI 추가"
```
