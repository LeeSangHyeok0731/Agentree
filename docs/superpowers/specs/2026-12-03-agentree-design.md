# Agentree 설계 문서

- 작성일: 2026-12-03
- 상태: 사용자 검토 대기

## 1. 목표

Claude Code가 한 작업 폴더에서 실행하는 **세션(최상위 모델)**과 그 아래로 분기하는 **서브에이전트**를 실시간 트리로 보여준다. 각 노드에서 어떤 모델이 어떤 역할을 하고 있는지 볼 수 있어야 한다.

- 한 폴더에서 세션이 여러 개 실행되면 최상위 노드도 여러 개가 나란히 표시된다.
- 화면은 두 가지를 제공한다. 메인은 **작은 데스크톱 창(Tauri)**이고, 보조는 **터미널 UI(ratatui)**다.
- 가벼운 실행 파일을 목표로 한다. 그래서 Rust를 중심으로 만든다.

### 용어

- **세션**: Claude Code를 한 번 실행해서 대화를 시작하고 끝낼 때까지의 대화 하나. 기록은 `~/.claude/projects/<인코딩된 폴더>/<세션ID>.jsonl`에 저장된다.
- **서브에이전트**: 세션(또는 다른 서브에이전트)이 Agent 도구로 실행한 하위 에이전트. 기록은 `<세션ID>/subagents/agent-<id>.jsonl`에, 메타데이터는 `agent-<id>.meta.json`에 저장된다.

## 2. 범위

### 포함

- 폴더 하나를 실시간으로 감시한다.
  - `agentree`를 실행하면 현재 폴더를, `agentree <경로>`를 실행하면 해당 폴더를 감시한다.
- 해당 폴더의 **전체 세션**을 보여준다. 최신 세션이 위에 오고, 실행 중인 세션은 강조한다.
- 미니멀 트리와 방향키로 선택하는 상세 패널을 둔다.
- TUI 실행 파일(`agentree`)과 데스크톱 창 실행 파일(`agentree-desktop`)을 만든다.
- `agentree --dump` 명령으로 트리를 텍스트로 한 번 출력한다. 디버깅과 검증에 쓴다.

### 제외 (이후 과제)

- 여러 폴더를 전환하는 메뉴
- 화면에 토큰 사용량 표시 (core는 읽어서 보관만 한다)
- 설치 파일 패키징과 배포

## 3. 구조

Cargo 워크스페이스 하나로 구성한다.

```
agentree/
├─ Cargo.toml              (workspace)
├─ crates/
│  ├─ core/                라이브러리: 탐색, 파싱, 트리 구성, 실시간 감시
│  ├─ tui/                 바이너리 agentree: ratatui 화면 + --dump
│  └─ desktop/             바이너리 agentree-desktop: Tauri 껍데기
└─ desktop-ui/             Tauri 창 안쪽 화면 (TypeScript, Vite, d3-hierarchy)
```

**의존 방향**: `tui`와 `desktop`은 `core`에만 의존한다. `core`는 화면에 대해 아무것도 모른다.

## 4. core 엔진

### 4.1 공개 인터페이스

```rust
// 폴더 경로를 받아 감시를 시작한다
Watcher::start(project_dir: &Path) -> Result<(Watcher, Snapshot, Receiver<Event>)>

struct Snapshot { sessions: Vec<Node> }   // 최신순

struct Node {
    id: NodeId,                 // 세션ID 또는 agentId
    kind: NodeKind,             // Session | Subagent
    model: Option<String>,      // 현재(마지막) 모델
    model_history: Vec<String>, // 세션 내 모델 변경 이력 (중복 연속 제거)
    title: Option<String>,      // 세션: ai-title 또는 첫 질문 앞부분
    agent_type: Option<String>, // 서브에이전트: agentType
    description: Option<String>,// 서브에이전트: description
    status: Status,             // Running | Done | Ended | Unknown
    started_at, last_active_at: Option<Timestamp>,
    tokens: TokenUsage,         // 보관만 (화면 표시는 범위 밖)
    orphan: bool,               // 부모를 찾지 못함
    children: Vec<Node>,
}

enum Event { NodeAdded{parent, node}, NodeUpdated{node}, ParseWarning{count} }
```

### 4.2 폴더 찾기

- `~/.claude/projects/*/*.jsonl`을 훑어서, 각 줄의 `cwd` 필드가 대상 폴더와 같은 세션을 고른다.
  - 경로는 정규화한 뒤 비교한다. Windows에서는 대소문자와 구분자 차이를 무시한다.
- 인코딩된 폴더 이름을 원래 경로로 되돌리는 방식은 쓰지 않는다. 하이픈이 섞이면 모호해지기 때문이다.
- 일치하는 기록 디렉터리를 찾으면 그 디렉터리를 감시 대상으로 삼는다.
- 아직 없으면 `projects/` 전체를 감시하다가 일치하는 디렉터리가 생기는 순간 전환한다.

### 4.3 파싱 규칙

**세션 노드** (`<세션ID>.jsonl`)
- `model`: `type: "assistant"` 줄의 `message.model`. 마지막 값을 현재 모델로 쓰고, 값이 바뀔 때마다 이력에 추가한다.
- `title`: `type: "ai-title"` 줄의 값. 없으면 첫 사용자 메시지 앞 40자를 쓴다.
- 시각: 첫 줄과 마지막 줄의 `timestamp`.
- 토큰: assistant 줄의 `message.usage`를 누적한다.

**서브에이전트 노드** (`subagents/agent-<id>.meta.json` + `.jsonl`)
- `agentType`, `description`, `model`, `toolUseId`, `finished`를 meta에서 읽는다.
- meta에 `model`이 없으면 해당 jsonl의 assistant 줄에서 찾는다. 2026-12-03 기준 실제 기록 101개 중 15개가 이 경우다.
- jsonl만 있고 meta가 아직 없으면 노드는 만들되, 역할 정보는 비워 둔다.

**부모 연결**
- 모든 기록(세션과 서브에이전트)에서 Agent 도구의 `tool_use` 블록 `id`를 색인한다. 그리고 서브에이전트의 `toolUseId`와 일치하는 곳을 부모로 삼는다.
- 서브에이전트 기록도 색인 대상이므로 2단계 이상의 트리가 같은 규칙으로 연결된다.
  - 실제 2단계 사례는 아직 관찰되지 않았다. 그래서 fixture로 검증한다.
- 부모를 찾지 못하면 해당 세션 바로 아래에 붙이고 `orphan = true`로 표시한다.

### 4.4 상태 판단

| 노드 | 조건 | 상태 |
|---|---|---|
| 서브에이전트 | 부모의 `tool_use`가 있고 그에 대한 `tool_result`가 아직 없다 | Running |
| 서브에이전트 | `tool_result`가 있거나 meta의 `finished: true` | Done |
| 세션 | `~/.claude/sessions/<pid>.json`에 적힌 프로세스가 살아 있음 (생성 시각까지 일치) | Running (활성) |
| 세션 | 프로세스가 살아 있어도 기록이 `continued-in`(다른 세션으로 넘김)으로 끝남. 그 뒤에 새 지시나 응답이 있으면 해당하지 않는다 | Ended |
| 세션 | (`sessions` 폴더가 없는 예전 Claude Code) 마지막 기록이 최근 5분 이내 | Running (활성) |
| 세션 | 그 외 | Ended |
| 공통 | 판단할 근거가 없다 | Unknown |

- 실행 중인 노드의 소요 시간은 현재 시각까지 계속 늘어난다.
- 세션 활성 기준(5분)은 상수로 두고, 나중에 설정으로 뺄 수 있게 한다.
- 프로세스 정보가 있을 때, 세션 프로세스가 끝났는데 Running이나 Unknown인 서브에이전트는 Ended로 본다. 감시는 재계산(최소 2초마다)할 때마다 프로세스를 다시 확인한다.

### 4.5 실시간 감시

- `notify` 크레이트로 기록 디렉터리를 재귀 감시한다.
- 파일별로 이미 읽은 **바이트 오프셋**을 저장하고, 변경이 오면 새로 추가된 부분만 읽는다.
- 끝이 줄바꿈으로 끝나지 않은 마지막 줄은 버퍼에 남겨 두었다가 다음 변경 때 이어서 읽는다.
- 이벤트는 100ms 동안 모았다가 한 번에 처리한다. 화면 쪽에는 바뀐 노드만 `Event`로 보낸다.
- 파일이 줄어들면(잘림, 재작성) 오프셋을 0으로 되돌리고 다시 읽는다.

### 4.6 견고성

- 기록 형식은 Claude Code 내부 형식이라 버전이 올라가면 바뀔 수 있다. 그래서 다음 원칙을 지킨다.
  - 모르는 필드는 무시한다.
  - 없는 필드는 `None`으로 둔다.
  - JSON으로 읽을 수 없는 줄은 건너뛰고 `ParseWarning` 개수에 더한다.
- 형식이 크게 바뀌는 경우의 대안으로 Claude Code hooks(SubagentStart/Stop)를 이벤트 소스로 쓸 수 있다. 이 방식은 사용자 설정을 수정해야 하므로 이번 범위에서는 구현하지 않는다.

## 5. 화면

### 5.1 공통 레이아웃과 조작

```
┌─ Agentree · C:\Users\USER\Desktop\Agentree ─────────────────┐
│ ● [opus]  설계 브레인스토밍      │ 모델   claude-haiku-5-5   │
│   ├─[✓ haiku]                   │ 역할   web-fetch          │
│   └─[● sonnet]  ◀ 선택됨        │        "문서 페이지 조회"   │
│ ○ [opus]  로그인 기능 구현       │ 상태   ✓ 완료             │
│   └─[✓ haiku]                   │ 시간   1m 43s             │
└──────────────────────────────────────────────────────────────┘
  ↑↓ 이동  ←→ 접기/펼치기  q 종료          경고 0
```

**트리 노드 표시**
- 상태 기호와 모델 줄임명만 표시한다.
  - `●`는 실행 중, `✓`는 완료, `○`는 종료, `?`는 부모 불명 또는 알 수 없음이다.
  - 모델 줄임명은 `claude-opus-5-5`를 `opus`로 줄인 형태다.
- 세션 노드에만 짧은 제목을 함께 붙인다.
- 모델 계열별로 색을 다르게 준다.

**상세 패널**
- 선택한 노드의 모델, 역할(타입과 설명), 상태, 소요 시간을 표시한다.
- 세션 노드면 모델 변경 이력도 함께 표시한다.

**조작**
- `↑` `↓`: 노드 이동
- `←` `→`: 접기/펼치기
- `q`: 종료

**동작 규칙**
- 새로 추가된 노드는 잠깐 강조한다.
- 새 노드가 들어와도 현재 선택은 유지한다.

### 5.2 TUI (`crates/tui`)

- ratatui와 crossterm을 쓴다.
- 들여쓰기 형태의 텍스트 트리를 그리고, 상세 패널은 오른쪽에 둔다.
- `--dump`를 붙이면 화면 없이 트리를 한 번 텍스트로 출력하고 종료한다.

### 5.3 데스크톱 (`crates/desktop` + `desktop-ui`)

- Tauri 2를 쓴다. core의 `Snapshot`과 `Event`는 Tauri 이벤트로 웹 화면에 전달한다.
- 트리는 위에서 아래로 분기하는 그래픽 트리다. d3-hierarchy로 노드 위치를 계산하고 SVG로 그린다.
- 기본 창 크기는 약 400×600이고 "항상 위에 표시" 토글을 둔다.
- 키 조작은 TUI와 같다.

## 6. 오류 처리

| 상황 | 동작 |
|---|---|
| 대상 폴더에 세션 기록이 없다 | 안내 문구를 표시하고 계속 감시한다. 세션이 생기면 자동으로 표시한다 |
| `~/.claude/projects`가 없다 | 안내 메시지를 출력하고 종료한다 (코드 1) |
| 깨진 줄이나 파일 | 건너뛰고 상태 표시줄의 경고 개수에 반영한다 |
| 부모를 찾지 못한 서브에이전트 | 세션 아래에 붙이고 `?`로 표시한다 |
| 파일 접근 권한 오류 | 해당 파일만 건너뛰고 경고 개수에 반영한다 |

## 7. 테스트

- **core 단위 테스트**: 직접 만든 fixture 기록으로 다음 상황을 검증한다.
  - 세션 2개 동시 실행
  - 2단계 서브에이전트
  - meta에 모델 누락
  - 쓰는 도중의 마지막 줄
  - 세션 중 모델 변경
  - 부모 불명
  - 깨진 줄
- **실시간 감시 테스트**: 임시 디렉터리에 기록 줄을 순서대로 추가하면서 `Event`의 순서와 내용을 검증한다.
- **TUI 테스트**: ratatui `TestBackend`로 렌더링 결과를 비교한다.
- **데스크톱**: 직접 실행해서 확인한다.
- **실제 기록 검증**: 개발 중 `agentree --dump`를 사용자 PC의 실제 기록에 실행해서 확인한다. 실제 기록 내용은 저장소에 넣지 않는다.

## 8. 개발 순서

작업 단위별로 잘게 나눠 커밋한다.

1. **core 파서와 `--dump`**: 실제 기록으로 연결과 모델 정확성을 확인한다.
2. **core 실시간 감시**: 새로 추가된 부분만 읽기와 이벤트 발생.
3. **TUI**: 트리, 상세 패널, 키 조작, 실시간 갱신.
4. **데스크톱 창**: core 연결, 그래픽 트리, 상세 패널, 항상 위 옵션.
