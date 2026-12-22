export type Kind = "Session" | "Subagent";
export type Status = "Running" | "Done" | "Ended" | "Unknown";

export interface HookCount {
  ok: number;
  failed: number;
  blocked: number;
}

/** 노드가 쓴 도구, MCP, 스킬, 훅의 횟수 (core Activity). */
export interface Activity {
  tools: Record<string, number>;
  mcp: Record<string, Record<string, number>>;
  skills: Record<string, number>;
  hooks: Record<string, HookCount>;
}

/** 대화 항목 (core conversation::Entry). */
export interface Entry {
  at: string | null;
  kind: "user" | "assistant" | "tool_call" | "tool_result" | "hook" | "interrupt" | "omitted";
  label: string;
  text: string;
  error: boolean;
  truncated: boolean;
}

export interface Node {
  id: string;
  kind: Kind;
  model: string | null;
  model_history: string[];
  title: string | null;
  agent_type: string | null;
  description: string | null;
  status: Status;
  started_at: string | null;
  last_active_at: string | null;
  orphan: boolean;
  /** 예전 데이터나 샘플에는 없을 수 있다 */
  activity?: Activity;
  children: Node[];
  // tokens 등 다른 필드는 무시한다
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
  | { kind: "check-error"; message: string };
