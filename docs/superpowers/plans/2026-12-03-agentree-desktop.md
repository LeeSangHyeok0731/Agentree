# Agentree 데스크톱 창 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 작은 Tauri 2 창(`agentree-desktop`)을 만든다. 창 안에는 세션과 서브에이전트가 위에서 아래로 갈라지는 그래픽 트리가 실시간으로 그려진다. 키 조작은 TUI와 같고, "항상 위" 토글을 둔다.

**Architecture:**
- `crates/desktop`(Rust)는 `agentree_core::start`로 감시를 시작한다. 스냅샷은 Rust 쪽이 들고 있다. 이벤트가 오면 짧은 시간 동안 모아 스냅샷에 반영하고, `{ snapshot, added }`를 Tauri 이벤트 `tree`로 보낸다. 웹 화면은 처음 한 번 `get_state` 명령으로 현재 상태를 받는다.
- `desktop-ui`(TypeScript, Vite)는 받은 스냅샷 위에 보기 상태를 둔다. 보기 상태는 활성만 보기, 접힘, 선택, 강조로 이루어진다. 이 상태로 보이는 숲(forest)을 만들고, d3-hierarchy로 좌표를 계산해 SVG로 그린다.
- 보기 로직(`view.ts`)과 표시 함수(`format.ts`)는 DOM에 의존하지 않는 순수 함수로 두고 vitest로 테스트한다. 그리는 부분(`render.ts`, `main.ts`)은 직접 실행해서 확인한다.

**Tech Stack:** Rust (edition 2024), tauri 2 / tauri-build 2, Vite, TypeScript, vitest, d3-hierarchy 3, @tauri-apps/api 2, @tauri-apps/cli 2

## Global Constraints

- 저장소: `C:/Users/USER/Desktop/Agentree`. 브랜치 없이 `main`에 작업 단위로 커밋한다. 메시지 끝에 빈 줄과 `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`를 붙인다.
- `.superpowers/`, `node_modules/`, `desktop-ui/dist/`, `crates/desktop/gen/`은 커밋하지 않는다. 필요한 항목은 `.gitignore`에 추가한다. `package-lock.json`과 `Cargo.lock`은 커밋한다.
- 실제 사용자 로그 내용(제목, 설명, 프롬프트)은 코드, 테스트, 샘플 데이터 어디에도 넣지 않는다. 샘플은 지어낸 값만 쓴다.
- Rust 커밋 전에 `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`를 모두 통과해야 한다.
- 프런트 커밋 전에 `npm test`(vitest run)와 `npm run build`(tsc --noEmit와 vite build)를 모두 통과해야 한다.
- 화면 문구는 한국어로 쓰고 TUI와 맞춘다. 상태 기호: `●` 실행 중, `✓` 완료, `○` 종료, `?` 알 수 없음 또는 부모 불명.
- 모델 색은 TUI와 같은 계열로 맞춘다: opus 자주(#c678dd), sonnet 청록(#56b6c2), haiku 초록(#98c379), fable 노랑(#e5c07b), 그 밖은 회색(#9aa0a6). 배경은 어두운 테마(#1e1f22)다.
- 직렬화 형태(core의 serde 기본값): `kind`는 `"Session"|"Subagent"`이고 `status`는 `"Running"|"Done"|"Ended"|"Unknown"`이다. 시각은 RFC 3339 문자열 또는 `null`이다.

## File Structure

```
crates/desktop/
  Cargo.toml          agentree-desktop (bin), tauri 2, agentree-core, serde
  build.rs            tauri_build::build()
  tauri.conf.json     창 400x600, 개발/빌드 명령, frontendDist
  capabilities/default.json   core:default + always-on-top 권한
  icons/              npx tauri icon으로 생성
  src/main.rs         인자 처리, 앱 시작
  src/bridge.rs       Shared 상태, drain_batch(순수, 테스트), 백그라운드 스레드
desktop-ui/
  package.json, tsconfig.json, vite.config.ts, index.html
  src/types.ts        Node, Snapshot, Update 타입
  src/format.ts       shortModel, statusSymbol, statusLabel, elapsedMs, formatDuration, modelColor
  src/view.ts         View 상태와 순수 동작(visibleForest, order, key, apply)
  src/layout.ts       d3-hierarchy로 좌표 계산(순수)
  src/render.ts       SVG 트리, 상세 패널, 상태 표시줄 DOM 갱신
  src/main.ts         Tauri 연결(없으면 샘플 데이터), 키 처리, 토글
  src/sample.ts       브라우저 미리보기용 지어낸 스냅샷
  src/style.css
  test/*.test.ts
```

---

### Task 1: desktop-ui 뼈대와 순수 로직(format, view)

**Files:** `desktop-ui/` 아래 package.json, tsconfig.json, vite.config.ts, index.html(빈 껍데기), src/types.ts, src/format.ts, src/view.ts, test/format.test.ts, test/view.test.ts. 루트 `.gitignore`도 수정한다.

**Interfaces (Produces):**
```ts
// types.ts
export type Kind = "Session" | "Subagent";
export type Status = "Running" | "Done" | "Ended" | "Unknown";
export interface Node {
  id: string; kind: Kind; model: string | null; model_history: string[];
  title: string | null; agent_type: string | null; description: string | null;
  status: Status; started_at: string | null; last_active_at: string | null;
  orphan: boolean; children: Node[];
  // tokens 등 다른 필드는 무시한다
}
export interface Snapshot { sessions: Node[]; warnings: number }
export interface Update { snapshot: Snapshot; added: string[] }

// format.ts (core display.rs를 옮긴 것)
export function shortModel(m: string): string;     // "claude-opus-5-5" → "opus"
export function statusSymbol(n: Node): string;     // orphan이면 "?"
export function statusLabel(n: Node): string;      // 실행 중/완료/종료/알 수 없음
export function elapsedMs(n: Node, now: number): number | null;
export function formatDuration(ms: number): string; // "1m 43s", "2h 05m"
export function modelColor(short: string): string;  // Global Constraints의 색

// view.ts
export const FLASH_MS = 1500;
export type Key = "up" | "down" | "left" | "right" | "toggleActive";
export interface View {
  snapshot: Snapshot; activeOnly: boolean; selected: string | null;
  collapsed: Set<string>; flash: Map<string, number>; // id → 추가된 시각(ms)
}
export function newView(snapshot: Snapshot, activeOnly: boolean): View;
export function isActive(n: Node): boolean;          // Running이거나 Running 자손이 있음
export interface VNode { node: Node; children: VNode[]; collapsed: boolean; hidden: number }
export function visibleForest(v: View): VNode[];     // 필터와 접힘 적용
export function order(forest: VNode[]): VNode[];     // 전위 순회(화면 이동 순서)
export function parentOf(v: View, id: string): string | null; // 보이는 숲 기준
export function handleKey(v: View, key: Key): void;  // 제자리 변경
export function applyUpdate(v: View, u: Update, now: number): void;
export function isFlashing(v: View, id: string, now: number): boolean;
export function selectedNode(v: View): Node | null;
```

동작 규칙은 TUI `crates/tui/src/app.rs`와 같다. 구현 전에 그 파일을 읽는다.
- `visibleForest`:
  - `activeOnly`면 `isActive`인 노드만 남긴다.
  - 접힌 노드(자식이 있고 `collapsed`에 들어 있음)는 자식 목록을 비운다. `hidden`에는 숨은 자식 수를 넣되, 필터를 통과한 자손만 센다.
- `handleKey`:
  - `up`/`down`: 전위 순서에서 이동한다. 양 끝에서 멈춘다.
  - `left`: 자식이 있고 펼쳐져 있으면 접는다. 아니면 부모로 이동한다.
  - `right`: 접혀 있으면 펼친다. 아니면 첫 자식으로 이동한다.
  - `toggleActive`: 모드를 바꾸고 선택을 보정한다.
- 선택 보정(`fixSelection`, 내부 함수): 동작은 TUI의 `fix_selection`과 같다.
  - 선택된 노드의 접힌 조상을 모두 펼친다.
  - 선택이 보이지 않으면 가장 가까운 보이는 조상으로, 그것도 없으면 첫 행으로, 행도 없으면 `null`로 옮긴다.
  - 이 보정은 `newView`, `applyUpdate`, `toggleActive` 뒤에 한다.
- `applyUpdate`:
  - `added` 중 이전 스냅샷에 없던 id를 `flash`에 기록한다.
  - 스냅샷을 교체한다.
  - `FLASH_MS`가 지난 flash 항목을 지운다.
  - 선택이 `null`이면 첫 세션을 후보로 삼는다.
  - 마지막으로 선택을 보정한다.

- [ ] **Step 1: 뼈대 만들기**

`desktop-ui/package.json`:
```json
{
  "name": "agentree-desktop-ui",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc --noEmit && vite build",
    "test": "vitest run",
    "tauri": "cd ../crates/desktop && tauri"
  }
}
```
의존성은 `npm install`로 최신 버전을 추가한다:
- 일반 의존성: `d3-hierarchy`, `@tauri-apps/api@^2`
- 개발 의존성: `typescript`, `vite`, `vitest`, `@types/d3-hierarchy`, `@tauri-apps/cli@^2`

설정 파일:
- `tsconfig.json`: `strict`, `target`/`lib` ES2022와 DOM, `module` ESNext, `moduleResolution` bundler, `noEmit`, `include: ["src", "test"]`.
- `vite.config.ts`: `server: { port: 5173, strictPort: true }`, `clearScreen: false`. Tauri 권장값을 따른다.
- `index.html`: 최소 형태로 둔다. 실제 내용은 Task 3에서 채운다.

루트 `.gitignore`에 다음을 추가한다:
```
node_modules/
desktop-ui/dist/
crates/desktop/gen/
```

- [ ] **Step 2: 실패하는 테스트 작성**

`test/format.test.ts`의 검사 항목:
- `shortModel`: `"claude-opus-5-5"`→`"opus"`, `"claude-3-5-haiku-20241022"`→`"haiku"`, `"gpt"`→`"gpt"`
- `formatDuration`: `103000`→`"1m 43s"`, `7500000`→`"2h 05m"`, `-5`→`"0m 00s"`
- `elapsedMs`:
  - Running이면 now까지 잰다.
  - Done이면 last_active_at까지 잰다.
  - started_at이 없으면 null이다.
  - 음수는 0으로 잘라낸다.
- `statusSymbol`: orphan이면 `"?"`다. 그 밖에는 상태별 4가지 기호를 쓴다.
- `modelColor`: 각 계열과 그 밖의 경우.

`test/view.test.ts`는 TUI의 `mixed` 픽스처를 그대로 옮긴다:
```
s1(Ended) ─┬ a1(Done) ── a2(Running)
           └ a3(Done)
s2(Running)
s3(Ended) ── b1(Done)
```
검사할 경우:
1. 활성만 모드의 전위 순서는 `[s1, a1, a2, s2]`이고 선택은 `s1`이다.
2. `toggleActive`로 전체 모드가 되면 순서는 `[s1,a1,a2,a3,s2,s3,b1]`이다. 한 번 더 누르면 활성만 모드로 돌아온다.
3. 전체 모드에서 a3를 선택한 뒤 활성만으로 바꾸면 선택은 s1이다. 전체 모드에서 b1을 선택한 뒤 활성만으로 바꾸면 선택은 s1이다(첫 행).
4. 활성만 모드에서 a2를 선택한다. 이어서 a2가 Done인 업데이트를 적용하면 순서는 `[s2]`이고 선택은 `s2`다.
5. 전체 모드에서 s1을 선택하고 `left`를 누르면 s1이 접히고, 순서는 `[s1,s2,s3,b1]`, s1의 `hidden`은 3이다. `right`를 누르면 다시 펼쳐진다. 펼친 뒤 한 번 더 `right`를 누르면 a1로 이동한다. a1에서 `left`를 누르면 a1이 접히고, 한 번 더 `left`를 누르면 s1로 이동한다.
6. `up`/`down`은 양 끝에서 멈춘다.
7. 새 노드 강조: `added: ["n1"]`이고 n1이 새 노드면 바로 `isFlashing`이 참이다. `FLASH_MS` 뒤에는 거짓이다. 이미 있던 id는 강조하지 않는다.
8. 실행 중인 세션이 없는 활성만 View는 순서가 비어 있고 `selectedNode`가 null이다.
9. 선택된 노드가 접힌 조상 아래로 이동하는 업데이트가 오면 조상이 펼쳐진다.

Run: `cd desktop-ui && npm test`
Expected: FAIL. 모듈이 아직 없다.

- [ ] **Step 3: 구현** — 위 Interfaces와 규칙대로 구현한다.

- [ ] **Step 4: 통과 확인** — `npm test`와 `npm run build`를 실행한다. vite build는 index.html만 있어도 통과해야 한다.

- [ ] **Step 5: 커밋**
```bash
git add .gitignore desktop-ui
git commit -m "feat(desktop-ui): 보기 로직과 표시 함수, 프런트 뼈대"
```

---

### Task 2: Tauri 껍데기 crate

**Files:** `crates/desktop/` 전체

**Interfaces:**
- Consumes: `agentree_core::{start, Snapshot, Event}`
- Produces:
  - Tauri 명령 `get_state() -> Update`
  - Tauri 이벤트 `"tree"` (payload `Update`)
  - `Update`의 JSON 형태는 `{ snapshot, project, added: string[] }`이다. `project`는 감시 중인 폴더의 표시용 경로다. Task 1의 TS `Update`에 `project: string` 필드를 추가한다.

`src/bridge.rs`:
```rust
#[derive(Clone, Serialize)]
pub struct Update { pub snapshot: Snapshot, pub project: String, pub added: Vec<String> }

/// 첫 이벤트를 받은 뒤 `window` 동안 더 모아서 스냅샷에 반영한다.
/// 새로 추가된 노드 id(이동은 제외)를 돌려준다. 채널이 닫혔으면 None.
pub fn drain_batch(snapshot: &mut Snapshot, rx: &Receiver<Event>, window: Duration) -> Option<Vec<String>>;
```
- `drain_batch`의 동작:
  - `rx.recv()`로 첫 이벤트를 막고 기다린다.
  - 이어서 `window` 안에 도착하는 이벤트를 `recv_timeout`으로 더 받는다. 남은 시간은 매번 다시 계산한다.
  - 각 이벤트를 `snapshot.apply`로 반영한다.
  - `NodeAdded` 중 적용 전에 스냅샷에 없던 id를 모은다. 노드를 찾는 헬퍼를 bridge 안에 둔다.
  - window는 50ms다.
- 백그라운드 스레드: `drain_batch`가 Some을 돌려줄 때마다 공유 상태 `Mutex<Update>`를 갱신하고 `app.emit("tree", update)`를 보낸다.
- `Watcher`는 앱이 끝날 때까지 살아 있어야 한다. `app.manage`로 보관하거나 스레드로 옮긴다.

`src/main.rs`:
- `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`
- 폴더를 정하는 순서는 첫 번째 비플래그 인자, 환경변수 `AGENTREE_DIR`, 현재 폴더다.
- `start` 실패 시: 창을 띄우기 전에 `eprintln!`하고 종료 코드 1로 끝낸다. 콘솔이 없는 릴리스 빌드에서는 메시지가 보이지 않는다. 이 제약은 README에 적는다.
- `tauri::Builder::default().manage(..).invoke_handler(tauri::generate_handler![get_state]).setup(|app| { 스레드 시작 })`

`Cargo.toml`:
- `name = "agentree-desktop"`, `edition = "2024"`
- 의존성: `tauri = { version = "2", features = [] }`, `serde = { version = "1", features = ["derive"] }`, `serde_json`, `agentree-core = { path = "../core" }`
- 빌드 의존성: `tauri-build = { version = "2" }`
- `[[bin]] name = "agentree-desktop"`
- 버전 3 알파를 잡지 않도록 반드시 "2"로 고정한다.

`tauri.conf.json` (Tauri 2 스키마):
```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Agentree",
  "version": "0.1.0",
  "identifier": "dev.agentree.desktop",
  "build": {
    "beforeDevCommand": { "script": "npm run dev", "cwd": "../../desktop-ui" },
    "beforeBuildCommand": { "script": "npm run build", "cwd": "../../desktop-ui" },
    "devUrl": "http://localhost:5173",
    "frontendDist": "../../desktop-ui/dist"
  },
  "app": {
    "windows": [{ "title": "Agentree", "width": 400, "height": 600, "minWidth": 320, "minHeight": 360 }],
    "security": { "csp": null }
  },
  "bundle": { "active": false, "icon": ["icons/icon.ico", "icons/icon.png"] }
}
```
`capabilities/default.json`: windows `["main"]`, permissions `["core:default", "core:window:allow-set-always-on-top"]`. 창 label이 기본값 "main"인지 확인한다.

아이콘: `crates/desktop/icons/source.svg`를 만든다. 어두운 바탕에 세 갈래로 갈라지는 나무 모양 선과 점을 그린 단순한 그림이면 된다. 그다음 `desktop-ui`에서 `npx tauri icon ../crates/desktop/icons/source.svg -o ../crates/desktop/icons`를 실행한다. 생성 파일 중 `icon.ico`, `icon.png`, `32x32.png`, `128x128.png`만 남긴다. 모바일과 Store용 이미지는 지운다.

- [ ] **Step 1: 실패하는 테스트 작성** (`bridge.rs`의 `#[cfg(test)]`)
  - `drain_batch`가 window 안에 보낸 이벤트 3개(NodeAdded 2개, NodeUpdated 1개)를 한 번에 반영하고, 새 id 2개를 돌려준다.
  - 이미 있는 id의 NodeAdded(이동)는 added에 넣지 않는다.
  - 송신자를 drop하면 None을 돌려준다.
  - 테스트에서 이벤트는 `std::sync::mpsc::channel`로 직접 보낸다.

Run: `cargo test -p agentree-desktop` → 컴파일 실패를 확인한다.

- [ ] **Step 2: 구현** — 위 설명대로 구현한다.

- [ ] **Step 3: 확인**
  - `cargo fmt --all`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `cargo build -p agentree-desktop`
  - 디버그 빌드는 devUrl을 쓰므로 dist가 없어도 컴파일되어야 한다. 만약 `frontendDist` 경로가 없다고 실패하면, 먼저 `desktop-ui`에서 `npm run build`를 실행하고 그 사실을 보고서에 적는다.

- [ ] **Step 4: 커밋**
```bash
git add crates/desktop Cargo.lock desktop-ui/src/types.ts
git commit -m "feat(desktop): Tauri 창 껍데기와 core 이벤트 연결"
```

---

### Task 3: 그래픽 트리와 화면

**Files:** `desktop-ui/index.html`, `src/style.css`, `src/layout.ts`, `src/render.ts`, `src/main.ts`, `src/sample.ts`, `test/layout.test.ts`

**레이아웃 (`layout.ts`, 순수):**
```ts
export interface Placed { v: VNode; x: number; y: number; parentId: string | null }
export interface Layout { nodes: Placed[]; width: number; height: number }
export function layoutForest(forest: VNode[], opts?: { dx?: number; dy?: number; pad?: number }): Layout;
```
- 보이지 않는 가상 루트 아래에 forest를 붙인다. `d3.hierarchy` 다음에 `d3.tree().nodeSize([dx, dy])`를 적용한다. 기본값은 dx=76(가로 간격), dy=56(세로 단계)이다.
- 가상 루트는 결과에서 뺀다. 세션은 맨 윗줄(y=pad)에 놓고, 아래로 갈수록 한 단계씩 y가 커진다.
- 모든 x가 pad 이상이 되도록 평행 이동한다. width와 height는 노드를 모두 담는 크기에 pad를 더한 값이다.
- `parentId`는 세션이면 null이다.
- 테스트할 항목:
  - 세션 2개 → 둘 다 같은 y, x는 서로 다르다.
  - 자식 → 부모보다 y가 dy만큼 크다.
  - 모든 x가 pad 이상이다.
  - 빈 숲 → nodes는 비어 있고, width와 height는 0보다 크다.

**화면 구성** (위에서 아래 순서, 어두운 테마, 시스템 고정폭 글꼴 13px):
1. 헤더 한 줄: `Agentree · {project 마지막 두 단계}`. 전체 경로는 title 툴팁으로 보여준다. 오른쪽에 버튼 두 개를 둔다.
   - `활성만`/`전체`: 클릭하면 `a` 키와 같은 동작을 한다.
   - `📌`: 항상 위 토글이다. 켜지면 강조 표시를 한다. 동작은 `getCurrentWindow().setAlwaysOnTop(bool)`이고 `t` 키로도 바꿀 수 있다.
2. 트리 영역(flex 1, 스크롤 가능): 하나의 SVG로 그린다.
   - 연결선: 부모 아래 가운데에서 자식 위 가운데까지 꺾인 선(`M x,y V mid H x2 V y2`)으로 잇는다. 색은 #4b4f56이다.
   - 노드: 둥근 사각형(높이 24, 폭은 글자에 맞추되 최소 56) 안에 `{기호} {짧은 모델}`을 쓴다.
     - 테두리와 글자는 모델 색이다.
     - 실행 중이면 테두리를 굵게 하고 기호가 천천히 깜빡인다(CSS animation).
     - 끝난 노드(Done, Ended)는 opacity 0.6이다.
   - 세션 노드: 사각형 아래 작은 회색 글씨로 제목을 붙인다. 최대 10자이고 넘치면 `…`를 단다.
   - 접힌 노드: 사각형 오른쪽 아래에 `+N`을 표시한다.
   - 선택된 노드: 흰색 바깥 테두리를 두른다. 강조 중인 노드는 노란 배경이 1.5초에 걸쳐 사라진다.
   - 노드 클릭: 선택한다. 더블클릭하면 접기와 펼치기를 바꾼다.
   - 선택이 바뀌면 선택 노드가 보이도록 트리 영역을 스크롤한다. 가까운 쪽 끝에 맞추는 동작(`scrollIntoView({block:"nearest", inline:"nearest"})`에 해당)이다.
   - 빈 화면 문구:
     - 세션이 없으면 `이 폴더에서 실행된 Claude Code 세션이 없습니다.`
     - 활성만 모드인데 보일 것이 없으면 `실행 중인 세션이 없습니다. a 키를 누르면 전체 세션을 봅니다.`
3. 상세 패널(고정 높이 약 130px, 위쪽 경계선): TUI의 `detail_lines`와 같은 항목을 같은 순서로 보여준다.
   - 세션: 제목 / 모델 / 이력(2개 이상일 때)
   - 서브에이전트: 모델 / 역할 / 설명
   - 공통: 상태(부모 불명이면 ` · 부모 불명`) / 시간
   - 라벨은 회색이다. 선택이 없으면 패널을 비운다.
4. 상태 표시줄: 왼쪽에 `↑↓ 이동  ←→ 접기/펼치기  a 전체/활성  t 항상 위`를, 오른쪽에 경고가 있을 때 `경고 N`을 표시한다. 글자는 회색이다.

**main.ts:**
- `window.__TAURI_INTERNALS__`가 있으면 Tauri 모드로 동작한다:
  - `invoke("get_state")`로 처음 상태를 받는다.
  - `listen("tree", e => applyUpdate(...))`로 이후 갱신을 받는다.
- Tauri가 없으면 `sample.ts`의 지어낸 스냅샷을 쓴다. 이 경우 3초마다 노드 하나를 Running에서 Done으로 바꾸고, 새 자식 하나를 추가하는 가짜 업데이트를 만든다. 브라우저 미리보기용이다.
- 키 처리:
  - 화살표와 `hjkl`로 이동하고, `a`로 보기 모드, `t`로 항상 위를 바꾼다.
  - `q`와 `Esc`는 `getCurrentWindow().close()`로 창을 닫는다. Tauri 모드일 때만 동작한다.
  - 처리한 키는 `preventDefault`한다.
- 다시 그리는 때: 키 입력, 업데이트, 그리고 1초 간격 타이머다. 타이머는 실행 중 노드의 시간 표시와 강조 만료를 반영하기 위한 것이다.
- 시작 모드는 활성만이다. URL에 `?all`이 있으면 전체 모드로 시작한다(미리보기용).

- [ ] **Step 1: layout 테스트를 작성한다(RED). 다음으로 layout을 구현한다(GREEN).**
- [ ] **Step 2: render/main/style/sample/index.html 구현**
- [ ] **Step 3: 확인** — `npm test`, `npm run build` 통과. `npm run dev` 후 브라우저에서 샘플 화면이 뜨는지 실행 확인(가능한 범위에서; 불가하면 보고서에 명시).
- [ ] **Step 4: 커밋**
```bash
git add desktop-ui
git commit -m "feat(desktop-ui): 그래픽 트리, 상세 패널, 키 조작과 항상 위 토글"
```

---

### Task 4: 통합 확인과 README

- [ ] `cd desktop-ui && npm run tauri build -- --no-bundle`로 릴리스 실행 파일을 만든다. 실행 파일 위치는 `target/release/agentree-desktop.exe`다. 이 단계는 컨트롤러가 직접 확인한다.
- [ ] 위 실행 파일을 이 저장소 폴더 인자로 실행해서 창이 뜨는지, 오류 없이 몇 초 유지되는지 확인한다.
- [ ] README에 데스크톱 절을 추가한다. 포함할 내용:
  - 준비물: Node 22 이상, `cd desktop-ui && npm install`
  - 개발 실행: `npm run tauri dev`
  - 빌드: `npm run tauri build -- --no-bundle`
  - 실행: `target/release/agentree-desktop.exe <폴더>` 또는 `AGENTREE_DIR`
  - 조작 키
  - 브라우저 미리보기: `npm run dev` 후 샘플 데이터
- [ ] 커밋: `docs: 데스크톱 창 사용법`
