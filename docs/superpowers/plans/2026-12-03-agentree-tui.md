# Agentree TUI Implementation Plan (계획 2/3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `agentree`를 플래그 없이 실행하면 터미널에 미니멀 트리(왼쪽)와 선택 노드 상세 패널(오른쪽)을 띄우고, 방향키로 이동·접기/펼치기, core 이벤트로 실시간 갱신한다.

**Architecture:** `crates/tui`에 세 모듈을 더한다. `app.rs`(화면과 무관한 상태: 행 목록, 선택, 접기, 이벤트 반영, 새 노드 강조) → `ui.rs`(ratatui로 App 그리기, 순수 렌더 함수) → `run.rs`(터미널 초기화, 키 입력 매핑, 이벤트 루프). core에는 상태 한국어 라벨 함수 하나만 추가한다.

**Tech Stack:** Rust 1.98 (edition 2024), ratatui (crossterm 백엔드, `ratatui::crossterm` 재노출 사용), agentree-core

**Spec:** `docs/superpowers/specs/2026-12-03-agentree-design.md` §5.1, §5.2

## Global Constraints

- 트리 노드 표시: 상태 기호 + 모델 줄임명만. 세션 노드에만 짧은 제목을 붙인다. `●` 실행 중, `✓` 완료, `○` 종료, `?` 부모 불명/알 수 없음.
- 모델 계열별 색: opus=Magenta, sonnet=Cyan, haiku=Green, fable=Yellow, 그 외=Gray.
- 상세 패널: 모델, 역할(타입, 설명), 상태, 소요 시간. 세션이면 제목과 모델 변경 이력. 토큰은 표시하지 않는다.
- 조작: `↑↓` 이동, `←→` 접기/펼치기, `q` 종료 (보조: `k j h l`, `Esc`, `Ctrl+C`). Windows는 키 Release 이벤트도 보내므로 Press만 처리한다.
- 새로 추가된 노드는 1.5초간 강조한다. 새 노드가 들어와도 현재 선택은 유지한다.
- 노드가 없으면 `dump::EMPTY_MESSAGE`를 보여준다. 경고가 있으면 하단에 `경고 N`.
- `--dump`, `--events` 동작은 그대로 유지한다.
- 사용자의 실제 기록 내용을 테스트나 커밋에 넣지 않는다.
- 작업 단위마다 커밋. 커밋 메시지 끝에 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. 브랜치를 만들지 않고 `main`에 커밋한다.
- 커밋 전 `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` 통과, 테스트 출력에 경고 없음.

## File Structure

```
crates/core/src/display.rs     (수정) status_label 추가
crates/tui/Cargo.toml          (수정) ratatui 의존성
crates/tui/src/app.rs          화면과 무관한 App 상태와 키 동작
crates/tui/src/ui.rs           App → ratatui 화면
crates/tui/src/run.rs          터미널 초기화, 키 매핑, 이벤트 루프
crates/tui/src/main.rs         (수정) 플래그 없으면 TUI 실행
README.md                      (수정) 사용법
```

---

### Task 1: App 상태 (행 목록, 선택, 접기, 이벤트 반영)

**Files:**
- Create: `crates/tui/src/app.rs`
- Modify: `crates/tui/src/main.rs` (`mod app;` 추가)

**Interfaces:**
- Consumes: `agentree_core::{Event, Node, NodeKind, Snapshot}`, `Snapshot::apply(&mut self, &Event)`
- Produces:
  - `app::Key::{Up, Down, Left, Right, Quit}`
  - `app::Row<'a> { pub node: &'a Node, pub parent: Option<&'a str>, pub prefix: String, pub collapsed: bool, pub hidden: usize }`
  - `app::App { pub project: String, pub snapshot: Snapshot, pub quit: bool, .. }`
  - `App::new(project: impl Into<String>, snapshot: Snapshot) -> App`
  - `App::rows(&self) -> Vec<Row<'_>>`, `App::selected_index(&self, rows: &[Row]) -> usize`, `App::selected_node(&self) -> Option<&Node>`
  - `App::handle_key(&mut self, key: Key)`, `App::apply(&mut self, ev: &Event, now: Instant)`, `App::is_flashing(&self, id: &str, now: Instant) -> bool`
  - `app::FLASH: Duration = 1500ms`

- [ ] **Step 1: 실패하는 테스트 작성**

`crates/tui/src/app.rs`:
```rust
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use agentree_core::{Event, Node, Snapshot};

#[cfg(test)]
mod tests {
    use super::*;
    use agentree_core::NodeKind;

    fn node(id: &str, kind: NodeKind, children: Vec<Node>) -> Node {
        let mut n = Node::new(id, kind);
        n.children = children;
        n
    }

    /// s1 ─┬ a1 ── a2
    ///     └ a3
    /// s2
    fn sample() -> App {
        let a1 = node("a1", NodeKind::Subagent, vec![node("a2", NodeKind::Subagent, vec![])]);
        let a3 = node("a3", NodeKind::Subagent, vec![]);
        let s1 = node("s1", NodeKind::Session, vec![a1, a3]);
        let s2 = node("s2", NodeKind::Session, vec![]);
        App::new("C:\\proj", Snapshot { sessions: vec![s1, s2], warnings: 0 })
    }

    fn ids(app: &App) -> Vec<String> {
        app.rows().iter().map(|r| r.node.id.clone()).collect()
    }

    fn selected(app: &App) -> String {
        app.selected_node().unwrap().id.clone()
    }

    #[test]
    fn rows_have_tree_prefixes_like_dump() {
        let app = sample();
        let rows = app.rows();
        let got: Vec<(&str, &str)> = rows.iter().map(|r| (r.node.id.as_str(), r.prefix.as_str())).collect();
        assert_eq!(
            got,
            [("s1", ""), ("a1", "├─ "), ("a2", "│  └─ "), ("a3", "└─ "), ("s2", "")]
        );
        assert_eq!(rows[2].parent, Some("a1"));
        assert_eq!(rows[0].parent, None);
    }

    #[test]
    fn starts_on_first_session_and_moves_with_clamping() {
        let mut app = sample();
        assert_eq!(selected(&app), "s1");
        app.handle_key(Key::Up);
        assert_eq!(selected(&app), "s1");
        for _ in 0..10 {
            app.handle_key(Key::Down);
        }
        assert_eq!(selected(&app), "s2");
        app.handle_key(Key::Up);
        assert_eq!(selected(&app), "a3");
    }

    #[test]
    fn left_collapses_then_goes_to_parent_right_expands_then_enters() {
        let mut app = sample();
        app.handle_key(Key::Down); // a1
        app.handle_key(Key::Left); // a1 접기
        assert_eq!(ids(&app), ["s1", "a1", "a3", "s2"]);
        let rows = app.rows();
        assert!(rows[1].collapsed);
        assert_eq!(rows[1].hidden, 1);
        app.handle_key(Key::Left); // 부모 s1로
        assert_eq!(selected(&app), "s1");
        app.handle_key(Key::Down); // a1
        app.handle_key(Key::Right); // 펼치기
        assert_eq!(ids(&app), ["s1", "a1", "a2", "a3", "s2"]);
        app.handle_key(Key::Right); // 첫 자식으로
        assert_eq!(selected(&app), "a2");
        app.handle_key(Key::Right); // 자식 없음: 그대로
        assert_eq!(selected(&app), "a2");
    }

    #[test]
    fn quit_key_sets_flag() {
        let mut app = sample();
        app.handle_key(Key::Quit);
        assert!(app.quit);
    }

    #[test]
    fn added_node_flashes_and_selection_is_kept() {
        let mut app = sample();
        app.handle_key(Key::Down); // a1
        let t = Instant::now();
        let ev = Event::NodeAdded { parent: Some("s2".into()), node: Node::new("b1", NodeKind::Subagent) };
        app.apply(&ev, t);
        assert_eq!(selected(&app), "a1");
        assert!(app.is_flashing("b1", t + Duration::from_millis(100)));
        assert!(!app.is_flashing("b1", t + FLASH + Duration::from_millis(1)));
        assert!(!app.is_flashing("a1", t));

        // 이미 있는 노드의 이동(NodeAdded 재전송)은 강조하지 않는다
        let moved = Event::NodeAdded { parent: Some("s2".into()), node: Node::new("a3", NodeKind::Subagent) };
        app.apply(&moved, t);
        assert!(!app.is_flashing("a3", t));
    }

    #[test]
    fn empty_app_selects_first_session_when_it_arrives() {
        let mut app = App::new("C:\\proj", Snapshot::default());
        assert!(app.selected_node().is_none());
        app.handle_key(Key::Down); // 빈 상태에서도 패닉 없음
        let ev = Event::NodeAdded { parent: None, node: Node::new("s1", NodeKind::Session) };
        app.apply(&ev, Instant::now());
        assert_eq!(selected(&app), "s1");
    }
}
```

`crates/tui/src/main.rs` 맨 위 `mod dump;` 아래에 추가:
```rust
mod app;
```

- [ ] **Step 2: 실패 확인**

Run: `cargo test -p agentree-tui`
Expected: 컴파일 실패 — `App`, `Key`, `FLASH` 없음

- [ ] **Step 3: 구현**

`crates/tui/src/app.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// 새로 추가된 노드를 강조하는 시간.
pub const FLASH: Duration = Duration::from_millis(1500);

/// 터미널 라이브러리와 무관한 키 입력.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Quit,
}

/// 화면에 보이는 트리 한 줄.
#[derive(Debug)]
pub struct Row<'a> {
    pub node: &'a Node,
    pub parent: Option<&'a str>,
    /// "├─ ", "│  └─ " 같은 가지 그림
    pub prefix: String,
    /// 자식이 있는데 접혀 있음
    pub collapsed: bool,
    /// 접혀서 숨은 하위 노드 수
    pub hidden: usize,
}

pub struct App {
    pub project: String,
    pub snapshot: Snapshot,
    pub quit: bool,
    selected: Option<String>,
    collapsed: HashSet<String>,
    flash: HashMap<String, Instant>,
}

impl App {
    pub fn new(project: impl Into<String>, snapshot: Snapshot) -> Self {
        let selected = snapshot.sessions.first().map(|n| n.id.clone());
        App {
            project: project.into(),
            snapshot,
            quit: false,
            selected,
            collapsed: HashSet::new(),
            flash: HashMap::new(),
        }
    }

    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut out = Vec::new();
        self.push_rows(&self.snapshot.sessions, None, "", &mut out);
        out
    }

    fn push_rows<'a>(&self, nodes: &'a [Node], parent: Option<&'a str>, indent: &str, out: &mut Vec<Row<'a>>) {
        for (i, n) in nodes.iter().enumerate() {
            let last = i + 1 == nodes.len();
            let (branch, next_indent) = match parent {
                None => ("", String::new()),
                Some(_) => (
                    if last { "└─ " } else { "├─ " },
                    format!("{indent}{}", if last { "   " } else { "│  " }),
                ),
            };
            let collapsed = !n.children.is_empty() && self.collapsed.contains(&n.id);
            out.push(Row {
                node: n,
                parent,
                prefix: format!("{indent}{branch}"),
                collapsed,
                hidden: if collapsed { count(&n.children) } else { 0 },
            });
            if !collapsed {
                self.push_rows(&n.children, Some(&n.id), &next_indent, out);
            }
        }
    }

    /// 선택된 행의 위치. 선택이 없거나 보이지 않으면 0.
    pub fn selected_index(&self, rows: &[Row]) -> usize {
        self.selected
            .as_deref()
            .and_then(|id| rows.iter().position(|r| r.node.id == id))
            .unwrap_or(0)
    }

    pub fn selected_node(&self) -> Option<&Node> {
        let id = self.selected.as_deref()?;
        find(&self.snapshot.sessions, id)
    }

    pub fn handle_key(&mut self, key: Key) {
        if key == Key::Quit {
            self.quit = true;
            return;
        }
        let rows = self.rows();
        if rows.is_empty() {
            return;
        }
        let idx = self.selected_index(&rows);
        let row = &rows[idx];
        let next = match key {
            Key::Up => idx.checked_sub(1).map(|i| rows[i].node.id.clone()),
            Key::Down => rows.get(idx + 1).map(|r| r.node.id.clone()),
            Key::Left => {
                if !row.node.children.is_empty() && !row.collapsed {
                    let id = row.node.id.clone();
                    drop(rows);
                    self.collapsed.insert(id);
                    return;
                }
                row.parent.map(str::to_owned)
            }
            Key::Right => {
                if row.collapsed {
                    let id = row.node.id.clone();
                    drop(rows);
                    self.collapsed.remove(&id);
                    return;
                }
                row.node.children.first().map(|c| c.id.clone())
            }
            Key::Quit => None,
        };
        if let Some(id) = next {
            self.selected = Some(id);
        }
    }

    /// core 이벤트를 반영한다. 새 노드는 강조하고, 선택은 유지한다.
    pub fn apply(&mut self, ev: &Event, now: Instant) {
        if let Event::NodeAdded { node, .. } = ev {
            if find(&self.snapshot.sessions, &node.id).is_none() {
                self.flash.insert(node.id.clone(), now);
            }
        }
        self.snapshot.apply(ev);
        self.flash.retain(|_, t| now.duration_since(*t) < FLASH);
        if self.selected.is_none() {
            self.selected = self.snapshot.sessions.first().map(|n| n.id.clone());
        }
    }

    pub fn is_flashing(&self, id: &str, now: Instant) -> bool {
        self.flash
            .get(id)
            .is_some_and(|t| now.saturating_duration_since(*t) < FLASH)
    }
}

fn count(nodes: &[Node]) -> usize {
    nodes.iter().map(|n| 1 + count(&n.children)).sum()
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes
        .iter()
        .find_map(|n| if n.id == id { Some(n) } else { find(&n.children, id) })
}
```

> `drop(rows)` 뒤에 `self`를 수정하는 부분이 빌림 검사기에 막히면, `rows`에서 필요한 값(id, collapsed 여부, parent, 첫 자식 id)을 먼저 지역 변수로 꺼낸 뒤 `rows`의 범위를 끝내는 방식으로 정리한다. 동작은 바꾸지 않는다.

`main.rs`에서 아직 `app`을 쓰지 않으므로 dead_code 경고가 나면 `mod app;` 위에 `#[allow(dead_code)] // Task 3에서 연결` 을 임시로 붙이고, Task 3에서 제거한다.

- [ ] **Step 4: 통과 확인**

Run: `cargo test -p agentree-tui`
Expected: 기존 2 + app 6 PASS, 경고 없음

- [ ] **Step 5: 커밋**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/tui
git commit -m "feat(tui): 트리 행, 선택, 접기, 이벤트 반영 상태 추가"
```

---

### Task 2: 화면 그리기 (ui)

**Files:**
- Modify: `crates/core/src/display.rs` (`status_label` 추가)
- Modify: `crates/tui/Cargo.toml` (ratatui)
- Create: `crates/tui/src/ui.rs`
- Modify: `crates/tui/src/main.rs` (`mod ui;`)

**Interfaces:**
- Consumes: Task 1의 `App`, `Row`, `App::{rows, selected_index, selected_node, is_flashing}`; `agentree_core::display::{elapsed, format_duration, short_model, status_symbol}`; `dump::EMPTY_MESSAGE`
- Produces:
  - `agentree_core::display::status_label(&Node) -> &'static str` ("실행 중" / "완료" / "종료" / "알 수 없음")
  - `ui::render(frame: &mut Frame, app: &App, now: DateTime<Utc>, instant: Instant)`
  - `ui::detail_lines(node: &Node, now: DateTime<Utc>) -> Vec<Line<'static>>`
  - `ui::model_color(short: &str) -> Color`

- [ ] **Step 1: core에 status_label 추가 (테스트 먼저)**

`crates/core/src/display.rs`의 `mod tests` 안에 추가:
```rust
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
```

Run: `cargo test -p agentree-core` → 컴파일 실패(`status_label` 없음) 확인 후, `status_symbol` 아래에 추가:
```rust
/// 상세 패널용 상태 이름.
pub fn status_label(node: &Node) -> &'static str {
    match node.status {
        Status::Running => "실행 중",
        Status::Done => "완료",
        Status::Ended => "종료",
        Status::Unknown => "알 수 없음",
    }
}
```
Run: `cargo test -p agentree-core` → PASS

- [ ] **Step 2: ratatui 추가**

Run: `cargo add -p agentree-tui ratatui`

이후 crossterm 타입은 반드시 `ratatui::crossterm`으로 쓴다(버전 불일치 방지). 아래 코드의 ratatui API(`Frame::area`, `Layout::areas`, `Block::bordered`, `Buffer::cell`)가 설치된 버전과 다르면 같은 의미의 API로 최소한 바꾸고 보고서에 적는다.

- [ ] **Step 3: 실패하는 테스트 작성**

`crates/tui/src/ui.rs`:
```rust
use std::time::Instant;

use agentree_core::display::{elapsed, format_duration, short_model, status_label, status_symbol};
use agentree_core::{Node, NodeKind, Status};
use chrono::{DateTime, Utc};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::app::{App, Row};
use crate::dump::EMPTY_MESSAGE;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Key;
    use agentree_core::Snapshot;
    use chrono::{Duration, TimeZone};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap()
    }

    fn sub(id: &str, model: &str, status: Status) -> Node {
        let mut n = Node::new(id, NodeKind::Subagent);
        n.model = Some(model.into());
        n.agent_type = Some("web-fetch".into());
        n.description = Some("문서 조회".into());
        n.status = status;
        n.started_at = Some(t0());
        n.last_active_at = Some(t0() + Duration::seconds(103));
        n
    }

    fn sample(warnings: usize) -> App {
        let mut s = Node::new("s1", NodeKind::Session);
        s.model = Some("claude-sonnet-5-5".into());
        s.model_history = vec!["claude-opus-5-5".into(), "claude-sonnet-5-5".into()];
        s.title = Some("설계 회의".into());
        s.status = Status::Running;
        s.started_at = Some(t0());
        let mut a1 = sub("a1", "claude-haiku-5-5", Status::Done);
        a1.children.push(sub("a2", "claude-haiku-5-5", Status::Running));
        s.children.push(a1);
        App::new("C:\\proj", Snapshot { sessions: vec![s], warnings })
    }

    /// 화면을 줄 단위 문자열로. 한글은 폭 2칸이라 뒤 칸이 공백으로 채워지므로,
    /// 한글 비교는 squash(공백 제거)로 한다.
    fn draw(app: &App, w: u16, h: u16) -> Vec<String> {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| render(f, app, t0() + Duration::seconds(120), Instant::now()))
            .unwrap();
        let buf = term.backend().buffer().clone();
        (0..h)
            .map(|y| (0..w).map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or("")).collect())
            .collect()
    }

    fn squash(lines: &[String]) -> String {
        lines.concat().replace(' ', "")
    }

    #[test]
    fn shows_header_tree_and_session_details() {
        let app = sample(0);
        let screen = draw(&app, 80, 12);
        let all = squash(&screen);
        assert!(all.contains("Agentree"), "{screen:#?}");
        assert!(all.contains("C:\\proj"));
        assert!(all.contains("●[sonnet]설계회의"));
        assert!(all.contains("├─✓[haiku]") || all.contains("└─✓[haiku]"));
        assert!(all.contains("└─●[haiku]"));
        // 세션이 선택되어 있으므로 세션 상세
        assert!(all.contains("제목설계회의"));
        assert!(all.contains("이력opus→sonnet"));
        assert!(all.contains("상태실행중"));
        assert!(all.contains("↑↓이동"));
        assert!(!all.contains("경고"));
    }

    #[test]
    fn selecting_subagent_shows_role_and_duration() {
        let mut app = sample(0);
        app.handle_key(Key::Down);
        let all = squash(&draw(&app, 80, 12));
        assert!(all.contains("모델claude-haiku-5-5"));
        assert!(all.contains("역할web-fetch"));
        assert!(all.contains("설명문서조회"));
        assert!(all.contains("상태완료"));
        assert!(all.contains("시간1m43s"));
    }

    #[test]
    fn collapsed_node_shows_hidden_count() {
        let mut app = sample(0);
        app.handle_key(Key::Down);
        app.handle_key(Key::Left);
        let all = squash(&draw(&app, 80, 12));
        assert!(all.contains("✓[haiku]▸1"));
        assert!(!all.contains("●[haiku]"));
    }

    #[test]
    fn empty_and_warning_states() {
        let app = App::new("C:\\proj", Snapshot { sessions: vec![], warnings: 3 });
        let all = squash(&draw(&app, 80, 12));
        let head: String = EMPTY_MESSAGE.replace(' ', "").chars().take(6).collect();
        assert!(all.contains(&head));
        assert!(all.contains("경고3"));
    }

    #[test]
    fn selected_row_scrolls_into_view() {
        let mut s = Node::new("s1", NodeKind::Session);
        s.status = Status::Ended;
        for i in 0..30 {
            s.children.push(sub(&format!("a{i:02}"), "claude-opus-5-5", Status::Done));
        }
        let mut app = App::new("p", Snapshot { sessions: vec![s], warnings: 0 });
        for _ in 0..30 {
            app.handle_key(Key::Down);
        }
        // 마지막 자식(a29)이 선택됨 → 상세 패널과 함께 마지막 행이 화면에 보여야 한다
        let screen = draw(&app, 80, 10);
        assert!(screen.iter().any(|l| l.contains("└─ ✓ [opus]")), "{screen:#?}");
    }

    #[test]
    fn model_colors_by_family() {
        assert_eq!(model_color("opus"), Color::Magenta);
        assert_eq!(model_color("sonnet"), Color::Cyan);
        assert_eq!(model_color("haiku"), Color::Green);
        assert_eq!(model_color("fable"), Color::Yellow);
        assert_eq!(model_color("?"), Color::Gray);
    }
}
```

`crates/tui/src/main.rs`의 mod 선언에 `mod ui;` 추가 (아직 미사용이면 Task 1과 같은 방식으로 임시 `#[allow(dead_code)]`).

Run: `cargo test -p agentree-tui` → 컴파일 실패(`render`, `model_color` 없음) 확인.

- [ ] **Step 4: 구현**

`crates/tui/src/ui.rs`의 `#[cfg(test)]` 위에 추가:
```rust
const KEYS_HELP: &str = " ↑↓ 이동  ←→ 접기/펼치기  q 종료";

pub fn render(frame: &mut Frame, app: &App, now: DateTime<Utc>, instant: Instant) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let [tree_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(body);

    frame.render_widget(
        Paragraph::new(format!(" Agentree · {}", app.project))
            .style(Style::new().add_modifier(Modifier::BOLD)),
        header,
    );
    render_tree(frame, app, instant, tree_area);
    render_detail(frame, app, now, detail_area);

    let mut foot = String::from(KEYS_HELP);
    if app.snapshot.warnings > 0 {
        foot.push_str(&format!("   경고 {}", app.snapshot.warnings));
    }
    frame.render_widget(Paragraph::new(foot).style(Style::new().fg(Color::DarkGray)), footer);
}

fn render_tree(frame: &mut Frame, app: &App, instant: Instant, area: Rect) {
    let block = Block::bordered().title(" 세션 ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = app.rows();
    if rows.is_empty() {
        frame.render_widget(Paragraph::new(EMPTY_MESSAGE).wrap(Wrap { trim: true }), inner);
        return;
    }
    let selected = app.selected_index(&rows);
    let height = inner.height.max(1) as usize;
    // 선택 행이 항상 보이도록 아래쪽 기준으로 스크롤
    let offset = (selected + 1).saturating_sub(height);
    let lines: Vec<Line> = rows
        .iter()
        .enumerate()
        .skip(offset)
        .take(height)
        .map(|(i, row)| tree_line(row, i == selected, app.is_flashing(&row.node.id, instant)))
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn tree_line(row: &Row, selected: bool, flashing: bool) -> Line<'static> {
    let n = row.node;
    let model = n.model.as_deref().map(short_model).unwrap_or("?").to_owned();
    let mut spans = vec![
        Span::raw(row.prefix.clone()),
        Span::styled(status_symbol(n).to_string(), status_style(n)),
        Span::raw(" "),
        Span::styled(format!("[{model}]"), Style::new().fg(model_color(&model))),
    ];
    if n.kind == NodeKind::Session {
        if let Some(t) = &n.title {
            spans.push(Span::raw(format!(" {t}")));
        }
    }
    if row.collapsed {
        spans.push(Span::styled(format!(" ▸{}", row.hidden), Style::new().fg(Color::DarkGray)));
    }
    let line = Line::from(spans);
    if selected {
        line.style(Style::new().add_modifier(Modifier::REVERSED))
    } else if flashing {
        line.style(Style::new().bg(Color::Yellow).fg(Color::Black))
    } else {
        line
    }
}

fn status_style(n: &Node) -> Style {
    if n.orphan {
        return Style::new().fg(Color::Yellow);
    }
    match n.status {
        Status::Running => Style::new().fg(Color::Green).add_modifier(Modifier::BOLD),
        Status::Done => Style::new().fg(Color::Blue),
        Status::Ended => Style::new().fg(Color::DarkGray),
        Status::Unknown => Style::new().fg(Color::Yellow),
    }
}

/// 모델 계열(줄임명)별 색.
pub fn model_color(short: &str) -> Color {
    match short {
        "opus" => Color::Magenta,
        "sonnet" => Color::Cyan,
        "haiku" => Color::Green,
        "fable" => Color::Yellow,
        _ => Color::Gray,
    }
}

fn render_detail(frame: &mut Frame, app: &App, now: DateTime<Utc>, area: Rect) {
    let block = Block::bordered().title(" 상세 ");
    match app.selected_node() {
        Some(n) => frame.render_widget(
            Paragraph::new(detail_lines(n, now)).block(block).wrap(Wrap { trim: false }),
            area,
        ),
        None => frame.render_widget(block, area),
    }
}

/// 상세 패널 내용.
pub fn detail_lines(n: &Node, now: DateTime<Utc>) -> Vec<Line<'static>> {
    let field = |label: &str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label}  "), Style::new().fg(Color::DarkGray)),
            Span::raw(value),
        ])
    };
    let dash = |v: &Option<String>| v.clone().unwrap_or_else(|| "-".into());
    let mut status = status_label(n).to_owned();
    if n.orphan {
        status.push_str(" · 부모 불명");
    }
    let time = elapsed(n, now).map(format_duration).unwrap_or_else(|| "-".into());
    let model = n.model.clone().unwrap_or_else(|| "알 수 없음".into());

    let mut lines = Vec::new();
    match n.kind {
        NodeKind::Session => {
            lines.push(field("제목", dash(&n.title)));
            lines.push(field("모델", model));
            if n.model_history.len() > 1 {
                let hist: Vec<&str> = n.model_history.iter().map(|m| short_model(m)).collect();
                lines.push(field("이력", hist.join(" → ")));
            }
        }
        NodeKind::Subagent => {
            lines.push(field("모델", model));
            lines.push(field("역할", dash(&n.agent_type)));
            lines.push(field("설명", dash(&n.description)));
        }
    }
    lines.push(field("상태", status));
    lines.push(field("시간", time));
    lines
}
```

- [ ] **Step 5: 통과 확인**

Run: `cargo test --workspace`
Expected: 모두 PASS(core +1, tui ui 6 추가), 경고 없음. 화면 테스트가 실패하면 `{screen:#?}` 출력으로 실제 화면을 보고 원인을 찾는다(구현을 고치고, 테스트 기대값은 명백히 틀린 경우에만 바꾸며 보고서에 적는다).

- [ ] **Step 6: 커밋**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/core/src/display.rs crates/tui Cargo.lock
git commit -m "feat(tui): 트리와 상세 패널 화면 그리기"
```

---

### Task 3: 이벤트 루프와 실행 연결

**Files:**
- Create: `crates/tui/src/run.rs`
- Modify: `crates/tui/src/main.rs`
- Modify: `README.md`

**Interfaces:**
- Consumes: `App::{new, handle_key, apply, quit}`, `app::Key`, `ui::render`, `agentree_core::start`
- Produces:
  - `run::map_key(k: KeyEvent) -> Option<Key>` (Press만)
  - `run::run(app: &mut App, rx: &Receiver<Event>) -> io::Result<()>`
  - `run::POLL: Duration = 250ms`
  - 바이너리: `agentree [경로]` → TUI, `--dump`/`--events`는 기존대로

- [ ] **Step 1: 실패하는 테스트 작성**

`crates/tui/src/run.rs`:
```rust
use std::io;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use agentree_core::Event;
use chrono::Utc;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as TermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::app::{App, Key};
use crate::ui;

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyEventState;

    fn key(code: KeyCode, mods: KeyModifiers, kind: KeyEventKind) -> KeyEvent {
        KeyEvent { code, modifiers: mods, kind, state: KeyEventState::NONE }
    }

    fn press(code: KeyCode) -> KeyEvent {
        key(code, KeyModifiers::NONE, KeyEventKind::Press)
    }

    #[test]
    fn maps_arrows_vim_keys_and_quit() {
        assert_eq!(map_key(press(KeyCode::Up)), Some(Key::Up));
        assert_eq!(map_key(press(KeyCode::Char('j'))), Some(Key::Down));
        assert_eq!(map_key(press(KeyCode::Left)), Some(Key::Left));
        assert_eq!(map_key(press(KeyCode::Char('l'))), Some(Key::Right));
        assert_eq!(map_key(press(KeyCode::Char('q'))), Some(Key::Quit));
        assert_eq!(map_key(press(KeyCode::Esc)), Some(Key::Quit));
        assert_eq!(
            map_key(key(KeyCode::Char('c'), KeyModifiers::CONTROL, KeyEventKind::Press)),
            Some(Key::Quit)
        );
        assert_eq!(map_key(press(KeyCode::Char('x'))), None);
    }

    #[test]
    fn ignores_release_and_repeat_events() {
        // Windows는 키를 뗄 때 Release 이벤트도 보낸다: 두 번 이동하면 안 된다
        assert_eq!(map_key(key(KeyCode::Down, KeyModifiers::NONE, KeyEventKind::Release)), None);
    }
}
```

`main.rs`에 `mod run;` 추가.

Run: `cargo test -p agentree-tui` → 컴파일 실패(`map_key` 없음) 확인.

- [ ] **Step 2: run.rs 구현**

`crates/tui/src/run.rs`의 `#[cfg(test)]` 위에 추가:
```rust
/// 키 입력을 기다리는 최대 시간. 이 주기로 화면(경과 시간)을 다시 그린다.
pub const POLL: Duration = Duration::from_millis(250);

/// 터미널 키 입력 → App 키. 누를 때(Press)만 처리한다.
pub fn map_key(k: KeyEvent) -> Option<Key> {
    if k.kind != KeyEventKind::Press {
        return None;
    }
    match k.code {
        KeyCode::Up | KeyCode::Char('k') => Some(Key::Up),
        KeyCode::Down | KeyCode::Char('j') => Some(Key::Down),
        KeyCode::Left | KeyCode::Char('h') => Some(Key::Left),
        KeyCode::Right | KeyCode::Char('l') => Some(Key::Right),
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => Some(Key::Quit),
        KeyCode::Char('q') | KeyCode::Esc => Some(Key::Quit),
        _ => None,
    }
}

/// 터미널을 전체 화면 모드로 바꾸고 종료할 때까지 그린다. 끝나면 항상 원래대로 돌려놓는다.
pub fn run(app: &mut App, rx: &Receiver<Event>) -> io::Result<()> {
    let mut terminal = ratatui::init();
    let result = event_loop(&mut terminal, app, rx);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal, app: &mut App, rx: &Receiver<Event>) -> io::Result<()> {
    while !app.quit {
        terminal.draw(|f| ui::render(f, app, Utc::now(), Instant::now()))?;
        if event::poll(POLL)? {
            if let TermEvent::Key(k) = event::read()? {
                if let Some(key) = map_key(k) {
                    app.handle_key(key);
                }
            }
        }
        // 감시 스레드가 보낸 변경을 모두 반영한다
        loop {
            match rx.try_recv() {
                Ok(ev) => app.apply(&ev, Instant::now()),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
    }
    Ok(())
}
```

- [ ] **Step 3: main.rs 연결**

`crates/tui/src/main.rs`에서 Task 1, 2의 임시 `#[allow(dead_code)]`를 제거하고, 마지막 `else if !dump { eprintln!(...) }` 분기를 TUI 실행으로 바꾼다. 구조:

```rust
    if !dump && !events {
        let mut app = app::App::new(path.display().to_string(), snapshot);
        let result = run::run(&mut app, &rx);
        drop(watcher);
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("화면을 그리는 중 오류가 났습니다: {e}");
                ExitCode::from(1)
            }
        };
    }
```

이 분기는 `agentree_core::start` 성공 직후, 덤프 출력보다 **앞**에 둔다(TUI 모드에서는 덤프를 출력하지 않는다). `--dump`, `--events` 경로는 기존 동작 그대로 유지한다. 기존 `eprintln!("(TUI 화면은 다음 단계에서 ...)")`는 삭제한다.

- [ ] **Step 4: README 사용법**

`README.md` 전체를 다음으로 교체:
````markdown
# Agentree

Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구.

## 사용법

```bash
cargo run --release -p agentree-tui            # 현재 폴더의 세션을 터미널 화면으로
cargo run --release -p agentree-tui -- <폴더>   # 지정한 폴더
cargo run --release -p agentree-tui -- --dump   # 트리를 텍스트로 한 번 출력
cargo run --release -p agentree-tui -- --events # 변경 이벤트를 JSON 줄로 계속 출력
```

조작: `↑↓` 이동, `←→` 접기/펼치기, `q` 종료

기호: `●` 실행 중, `✓` 완료, `○` 종료, `?` 부모 불명·알 수 없음
````

- [ ] **Step 5: 확인**

Run: `cargo test --workspace` → 모두 PASS, 경고 없음
Run: `cargo build --release -p agentree-tui` → 성공
Run: `cargo run -q -p agentree-tui -- --dump C:/Users/USER/Desktop/Agentree` → 기존처럼 트리 텍스트 출력(내용은 보고서에 옮기지 않는다)

TUI 자체는 대화형 터미널이 필요하므로 자동 실행하지 않는다. 화면은 Task 2의 TestBackend 테스트로 검증된 상태다.

- [ ] **Step 6: 커밋**

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
git add crates/tui README.md
git commit -m "feat(tui): 터미널 화면 이벤트 루프 연결"
```
