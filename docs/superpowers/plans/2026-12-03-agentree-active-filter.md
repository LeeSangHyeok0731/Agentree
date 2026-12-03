# Agentree TUI 활성만 보기 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** TUI를 켜면 기본으로 실행 중인 노드만 보여주고, `a` 키로 전체 보기와 활성만 보기를 오갈 수 있게 한다. `--all`로 전체 보기로 시작할 수 있다.

**Architecture:** 필터는 `app.rs`의 행 목록 생성(`rows`)에서만 적용한다. snapshot 자체는 건드리지 않는다. 노드는 자신이 실행 중이거나 실행 중인 자손이 있으면 "활성"이다. 이렇게 해서 완료된 부모가 실행 중인 자식을 잇는 연결선은 유지한다. 필터나 이벤트로 선택 노드가 사라지면 가장 가까운 보이는 조상, 그다음 첫 행으로 선택을 옮긴다.

**Tech Stack:** Rust (edition 2024), ratatui 0.30, agentree-core

## Global Constraints

- 기본 모드는 활성만 보기(`active_only = true`)다. `a` 키로 바꾸고, `--all` 플래그를 주면 전체 보기로 시작한다.
- 활성의 정의: `status == Status::Running`인 노드, 또는 그런 자손이 하나라도 있는 노드.
- 트리 창 제목에 현재 모드를 표시한다: ` 세션 · 활성만 ` / ` 세션 · 전체 `.
- 활성만 모드에서 보일 행이 없으면 `실행 중인 세션이 없습니다. a 키를 누르면 전체 세션을 봅니다.`를 표시한다. 세션이 아예 없으면 기존 `EMPTY_MESSAGE`를 표시한다.
- 도움말에 `a 전체/활성`을 추가한다.
- `--dump`, `--events` 동작은 바꾸지 않는다.
- 커밋은 `main`에 작업 단위로 한다. 메시지 끝에 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`를 붙인다.
- 커밋 전에 `cargo fmt --all`과 `cargo clippy --workspace --all-targets -- -D warnings`를 통과해야 하고, 테스트 출력에 경고가 없어야 한다.

---

### Task 1: App 필터, 토글, 선택 보정

**Files:**
- Modify: `crates/tui/src/app.rs`
- Modify: `crates/tui/src/run.rs` (`a` 키 매핑)
- Modify: `crates/tui/src/ui.rs`, `crates/tui/src/main.rs` (`App::new` 호출부 인자 추가만)

**Interfaces:**
- Produces:
  - `Key::ToggleActive`
  - `App::new(project: impl Into<String>, snapshot: Snapshot, active_only: bool) -> App`
  - `pub active_only: bool` 필드
  - `app::is_active(n: &Node) -> bool`
  - `run::map_key`가 `'a'`를 `Key::ToggleActive`로 매핑

- [ ] **Step 1: 기존 호출부를 새 시그니처로 옮기기**

`App::new`에 세 번째 인자 `active_only: bool`를 추가한다. 기존 테스트(app.rs, ui.rs)의 모든 `App::new(...)` 호출은 전체 트리 동작을 검증하므로 `false`를 넘긴다. `main.rs`는 지금은 `true`를 넘기고, Task 2에서 `--all`과 연결한다. 이 단계에서는 시그니처만 바꾸고, 필드에 저장만 하며 필터는 아직 적용하지 않는다.

Run: `cargo test --workspace`
Expected: 기존 테스트가 모두 PASS

- [ ] **Step 2: 실패하는 테스트 작성**

`crates/tui/src/app.rs`의 `mod tests`에 추가한다:
```rust
    fn with_status(mut n: Node, s: agentree_core::Status) -> Node {
        n.status = s;
        n
    }

    /// s1(Ended) ─┬ a1(Done) ── a2(Running)
    ///            └ a3(Done)
    /// s2(Running)
    /// s3(Ended) ── b1(Done)
    fn mixed(active_only: bool) -> App {
        use agentree_core::Status::*;
        let a2 = with_status(node("a2", NodeKind::Subagent, vec![]), Running);
        let a1 = with_status(node("a1", NodeKind::Subagent, vec![a2]), Done);
        let a3 = with_status(node("a3", NodeKind::Subagent, vec![]), Done);
        let s1 = with_status(node("s1", NodeKind::Session, vec![a1, a3]), Ended);
        let s2 = with_status(node("s2", NodeKind::Session, vec![]), Running);
        let b1 = with_status(node("b1", NodeKind::Subagent, vec![]), Done);
        let s3 = with_status(node("s3", NodeKind::Session, vec![b1]), Ended);
        App::new("p", Snapshot { sessions: vec![s1, s2, s3], warnings: 0 }, active_only)
    }

    #[test]
    fn active_only_keeps_running_nodes_and_their_ancestors() {
        let app = mixed(true);
        let rows = app.rows();
        let got: Vec<(&str, &str)> =
            rows.iter().map(|r| (r.node.id.as_str(), r.prefix.as_str())).collect();
        // a3, s3, b1은 숨고, a1은 실행 중인 a2를 잇기 위해 남는다. a1은 이제 마지막 형제다.
        assert_eq!(got, [("s1", ""), ("a1", "└─ "), ("a2", "   └─ "), ("s2", "")]);
        assert_eq!(selected(&app), "s1");
    }

    #[test]
    fn toggle_switches_between_active_and_all() {
        let mut app = mixed(true);
        app.handle_key(Key::ToggleActive);
        assert!(!app.active_only);
        assert_eq!(ids(&app), ["s1", "a1", "a2", "a3", "s2", "s3", "b1"]);
        app.handle_key(Key::ToggleActive);
        assert!(app.active_only);
        assert_eq!(ids(&app), ["s1", "a1", "a2", "s2"]);
    }

    #[test]
    fn hidden_selection_moves_to_nearest_visible_ancestor_or_first_row() {
        let mut app = mixed(false);
        // a3 선택 후 활성만: a3은 숨고 부모 s1이 보이므로 s1로
        for _ in 0..3 {
            app.handle_key(Key::Down);
        }
        assert_eq!(selected(&app), "a3");
        app.handle_key(Key::ToggleActive);
        assert_eq!(selected(&app), "s1");

        // b1 선택 후 활성만: 조상 s3도 숨으므로 첫 행으로
        app.handle_key(Key::ToggleActive);
        for _ in 0..10 {
            app.handle_key(Key::Down);
        }
        assert_eq!(selected(&app), "b1");
        app.handle_key(Key::ToggleActive);
        assert_eq!(selected(&app), "s1");
    }

    #[test]
    fn finished_selected_node_falls_back_after_update() {
        let mut app = mixed(true);
        app.handle_key(Key::Down);
        app.handle_key(Key::Down);
        assert_eq!(selected(&app), "a2");
        let mut done = Node::new("a2", NodeKind::Subagent);
        done.status = agentree_core::Status::Done;
        app.apply(&Event::NodeUpdated { node: done }, Instant::now());
        // s1 가지 전체가 비활성이 되므로 s2만 남는다
        assert_eq!(ids(&app), ["s2"]);
        assert_eq!(selected(&app), "s2");
    }

    #[test]
    fn new_app_in_active_mode_selects_first_visible_row() {
        let app = mixed(true);
        assert_eq!(selected(&app), "s1");
        let mut only_ended = Node::new("x", NodeKind::Session);
        only_ended.status = agentree_core::Status::Ended;
        let empty = App::new("p", Snapshot { sessions: vec![only_ended], warnings: 0 }, true);
        assert!(empty.rows().is_empty());
        assert!(empty.selected_node().is_none());
    }
```

`crates/tui/src/run.rs`의 `maps_arrows_vim_keys_and_quit` 테스트에 다음을 추가한다:
```rust
        assert_eq!(map_key(press(KeyCode::Char('a'))), Some(Key::ToggleActive));
```

Run: `cargo test -p agentree-tui`
Expected: 컴파일 실패 — `Key::ToggleActive`가 없음

- [ ] **Step 3: 구현**

`app.rs`:

1. `Key`에 `ToggleActive`를 추가한다. `use agentree_core::{Event, Node, Snapshot, Status};`로 바꾼다.
2. 다음 함수를 추가한다:
```rust
/// 실행 중이거나 실행 중인 자손이 있는 노드.
pub fn is_active(n: &Node) -> bool {
    n.status == Status::Running || n.children.iter().any(is_active)
}
```
3. `push_rows`는 보이는 형제만으로 `last`를 계산한다:
```rust
        let visible: Vec<&'a Node> = nodes.iter().filter(|n| self.shows(n)).collect();
        for (i, n) in visible.iter().copied().enumerate() {
            let last = i + 1 == visible.len();
            // (이하 기존 로직, hidden은 count 대신 count_shown(&n.children)을 쓴다)
```
   여기에 필요한 헬퍼:
```rust
    fn shows(&self, n: &Node) -> bool {
        !self.active_only || is_active(n)
    }

    fn count_shown(&self, nodes: &[Node]) -> usize {
        nodes
            .iter()
            .filter(|n| self.shows(n))
            .map(|n| 1 + self.count_shown(&n.children))
            .sum()
    }
```
   이제 쓰이지 않는 `count` 함수는 지운다.
4. 선택 보정을 추가한다. `reveal_selected` 뒤에 호출하고, `new`, `apply`, `ToggleActive` 처리의 끝에서 부른다:
```rust
    /// 선택 노드가 보이지 않으면 가장 가까운 보이는 조상으로, 없으면 첫 행으로 옮긴다.
    fn fix_selection(&mut self) {
        self.reveal_selected();
        let visible: Vec<String> = self.rows().iter().map(|r| r.node.id.clone()).collect();
        if let Some(id) = self.selected.as_deref()
            && visible.iter().any(|v| v == id)
        {
            return;
        }
        let fallback = self
            .selected
            .as_deref()
            .and_then(|id| ancestors(&self.snapshot.sessions, id))
            .and_then(|path| path.into_iter().rev().find(|a| visible.contains(a)))
            .or_else(|| visible.first().cloned());
        self.selected = fallback;
    }
```
5. `App::new(project, snapshot, active_only)`: 필드를 채운 뒤 `selected`를 첫 세션으로 두고 `fix_selection()`을 호출한다.
6. `handle_key`: `Quit` 처리 바로 다음에 아래를 넣는다. `rows`가 비었는지 검사하는 것보다 앞이어야 한다:
```rust
        if key == Key::ToggleActive {
            self.active_only = !self.active_only;
            self.fix_selection();
            return;
        }
```
   `match key`의 나머지 팔에 `Key::ToggleActive => None`을 추가한다.
7. `apply`: 끝의 `if self.selected.is_none() {...}`와 `self.reveal_selected()`를 다음으로 바꾼다. 선택이 없으면 첫 세션을 후보로 둔 뒤 `self.fix_selection()`을 호출한다.

`run.rs`의 `map_key`에 다음을 추가한다:
```rust
        KeyCode::Char('a') => Some(Key::ToggleActive),
```

- [ ] **Step 4: 통과 확인**

Run: `cargo test --workspace`
Expected: 모두 PASS(app 5개, run 1개 추가)이고 경고 없음.

- [ ] **Step 5: 커밋**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/tui
git commit -m "feat(tui): 활성 노드만 보기 필터와 a 키 토글"
```

---

### Task 2: 화면 표시, `--all` 플래그, README

**Files:**
- Modify: `crates/tui/src/ui.rs`, `crates/tui/src/main.rs`, `README.md`

**Interfaces:**
- Consumes: `App.active_only`, `App::rows`, `App::new(.., active_only)`
- Produces: `ui::ACTIVE_EMPTY_MESSAGE: &str`, 그리고 `agentree --all`

- [ ] **Step 1: 실패하는 테스트 작성**

`crates/tui/src/ui.rs`의 `mod tests`에 추가한다:
```rust
    #[test]
    fn title_shows_mode_and_help_mentions_toggle() {
        let mut app = App::new("p", sample(0).snapshot, true);
        let all = squash(&draw(&app, 100, 12));
        assert!(all.contains("세션·활성만"), "{all}");
        assert!(all.contains("a전체/활성"));
        app.handle_key(Key::ToggleActive);
        let all = squash(&draw(&app, 100, 12));
        assert!(all.contains("세션·전체"));
    }

    #[test]
    fn active_mode_with_nothing_running_explains_how_to_see_all() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.status = Status::Ended;
        let app = App::new("p", Snapshot { sessions: vec![s], warnings: 0 }, true);
        let all = squash(&draw(&app, 100, 12));
        let head: String = ACTIVE_EMPTY_MESSAGE.replace(' ', "").chars().take(8).collect();
        assert!(all.contains(&head), "{all}");
    }
```
(`sample(0)`는 기존 헬퍼다. snapshot 필드는 pub이다.)

Run: `cargo test -p agentree-tui`
Expected: 컴파일 실패 — `ACTIVE_EMPTY_MESSAGE`가 없음

- [ ] **Step 2: 구현**

`ui.rs`:
```rust
pub const ACTIVE_EMPTY_MESSAGE: &str =
    "실행 중인 세션이 없습니다. a 키를 누르면 전체 세션을 봅니다.";
const KEYS_HELP: &str = " ↑↓ 이동  ←→ 접기/펼치기  a 전체/활성  q 종료";
```
- `render_tree`: 블록 제목을 `if app.active_only { " 세션 · 활성만 " } else { " 세션 · 전체 " }`로 바꾼다. 행이 비었을 때 `app.snapshot.sessions.is_empty()`이면 `EMPTY_MESSAGE`를, 아니면 `ACTIVE_EMPTY_MESSAGE`를 표시한다. 활성만 모드가 아닌데 행이 비는 경우는 세션이 없을 때뿐이다.

`main.rs`:
- `let all = args.iter().any(|a| a == "--all");`를 추가한다.
- TUI 분기에서 `app::App::new(path.display().to_string(), snapshot, !all)`로 호출한다.

`README.md` 사용법 블록에 다음 한 줄을 추가한다:
```
cargo run --release -p agentree-tui -- --all    # 전체 세션 보기로 시작 (기본은 실행 중인 것만)
```
조작 줄은 `조작: ↑↓ 이동, ←→ 접기/펼치기, a 전체/활성 전환, q 종료`로 바꾼다.

- [ ] **Step 3: 통과 확인**

Run: `cargo test --workspace`. 모두 PASS이고 경고가 없어야 한다.
Run: `cargo build --release -p agentree-tui`. 성공해야 한다.

- [ ] **Step 4: 커밋**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/tui README.md
git commit -m "feat(tui): 보기 모드 표시, --all 플래그, 사용법 갱신"
```
