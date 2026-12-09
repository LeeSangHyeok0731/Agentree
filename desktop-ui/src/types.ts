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
