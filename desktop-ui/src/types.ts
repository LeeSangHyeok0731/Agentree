export type Kind = "Session" | "Subagent";
export type Status = "Running" | "Done" | "Ended" | "Unknown";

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
