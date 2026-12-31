export type Kind = "Session" | "Subagent";
export type Status = "Running" | "Done" | "Ended" | "Unknown";

export interface HookCount {
  ok: number;
  failed: number;
  blocked: number;
}

/** 켜져 있는 모든 폴더를 볼 때의 프로젝트 이름 (desktop main.rs와 같다). */
export const ALL_PROJECTS = "*";

/** 노드가 쓴 도구, MCP, 스킬, 훅의 횟수 (core Activity). */
export interface Activity {
  tools: Record<string, number>;
  mcp: Record<string, Record<string, number>>;
  skills: Record<string, number>;
  hooks: Record<string, HookCount>;
}

/** 쓴 토큰 (core TokenUsage). input은 캐시를 뺀 값이다. */
export interface TokenUsage {
  input: number;
  output: number;
  cache_read: number;
  cache_creation: number;
}

/** 대화 항목 (core conversation::Entry). */
export interface Entry {
  at: string | null;
  kind: "user" | "assistant" | "tool_call" | "tool_result" | "hook" | "interrupt" | "compact" | "omitted";
  label: string;
  text: string;
  error: boolean;
  truncated: boolean;
}

/** 열어 둔 대화에서 바뀐 것 (core conversation::Change). */
export type ConversationChange =
  | { kind: "same" }
  | { kind: "appended"; entries: Entry[] }
  | { kind: "reset"; entries: Entry[] };

export interface Node {
  id: string;
  kind: Kind;
  /** 여러 폴더를 함께 볼 때 세션이 속한 폴더 */
  project?: string | null;
  model: string | null;
  model_history: string[];
  title: string | null;
  agent_type: string | null;
  description: string | null;
  status: Status;
  /** 실행 중인 세션이 사용자의 입력을 기다리는지 */
  waiting?: boolean;
  started_at: string | null;
  last_active_at: string | null;
  orphan: boolean;
  /** 예전 데이터나 샘플에는 없을 수 있다 */
  activity?: Activity;
  tokens?: TokenUsage;
  /** 마지막 응답 때의 컨텍스트 크기(토큰) */
  context?: number | null;
  /** 세션을 끝낼 때 적힌 비용. partial이면 빠진 비용이 있다 (core Cost) */
  cost?: { usd: number; partial: boolean } | null;
  /** PR 주소. 최근 것이 마지막 */
  prs?: string[];
  children: Node[];
}

export interface Snapshot {
  sessions: Node[];
  warnings: number;
}

export interface Update {
  project: string;
  snapshot: Snapshot;
  added: string[];
}

/** core model::Event. 노드는 항상 children이 비어 있다. */
export type TreeEvent =
  | { type: "NodeAdded"; parent: string | null; node: Node }
  | { type: "NodeUpdated"; node: Node }
  | { type: "ParseWarning"; count: number };

/** 데스크톱이 보내는 갱신 (desktop bridge::Message). seq는 보낼 때마다 1씩 오른다. */
export type Message =
  | { kind: "full"; seq: number; project: string; snapshot: Snapshot; loading: boolean }
  | { kind: "patch"; seq: number; project: string; events: TreeEvent[]; added: string[] };

/** 앱을 켤 때 준 인자 중 화면이 알아야 하는 것 (desktop StartOptions). */
export interface StartOptions {
  all: boolean;
  notify: boolean;
  /** 인자를 잘못 준 이유 */
  error: string | null;
}

/** 자동 업데이트 진행 상태. */
export type UpdateState =
  | { kind: "none" }
  | { kind: "available"; version: string }
  | { kind: "downloading"; percent: number | null }
  | { kind: "installing" }
  | { kind: "error"; message: string }
  /** 업데이트 확인 버튼을 눌러 확인하는 중 */
  | { kind: "checking" }
  /** 확인했더니 최신. 잠깐 보여주고 감춘다 */
  | { kind: "latest"; version: string }
  | { kind: "check-error"; message: string }
  /** AGENTREE_NO_UPDATE로 꺼 두었는데 버튼을 눌렀다. 잠깐 보여주고 감춘다 */
  | { kind: "disabled" };
