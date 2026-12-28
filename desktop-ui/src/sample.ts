import type { Entry, Node, Snapshot, Status, Update } from "./types";

const t0 = Date.now() - 12 * 60_000;
const iso = (offsetMin: number) => new Date(t0 + offsetMin * 60_000).toISOString();

function mk(id: string, over: Partial<Node>): Node {
  return {
    id,
    kind: "Subagent",
    model: "claude-sonnet-5-5",
    model_history: [],
    title: null,
    agent_type: null,
    description: null,
    status: "Done",
    started_at: iso(1),
    last_active_at: iso(5),
    orphan: false,
    children: [],
    ...over,
  };
}

/** 업데이트 확인을 눌렀을 때 버전 자리에 보이는 글자. */
export const SAMPLE_VERSION = "개발 화면";

/** 지어낸 PR 제목. 8번은 제목을 읽지 못한 경우를 보여준다. */
export const sampleTitles: Record<string, string> = {
  "https://github.com/sample/app/pull/12": "feat: 로그인 상태 유지",
  "https://github.com/sample/app/pull/11": "fix: 세션이 끝난 뒤에도 토큰이 남는 문제",
  "https://github.com/sample/app/pull/10": "refactor: 인증 모듈 나누기",
  "https://github.com/sample/app/pull/9": "test: 로그인 흐름 테스트 추가",
};

/** 브라우저 미리보기용으로 지어낸 데이터. */
export function sampleSnapshot(): Snapshot {
  return {
    warnings: 1,
    sessions: [
      mk("sample-a", {
        kind: "Session",
        title: "샘플 세션 A 로그인 흐름 점검",
        model: "claude-opus-5-5",
        model_history: ["claude-sonnet-5-5", "claude-opus-5-5"],
        status: "Running",
        started_at: iso(0),
        tokens: { input: 1240, output: 45_300, cache_read: 3_400_000, cache_creation: 120_000 },
        context: 164_200,
        cost: { usd: 11.857, partial: true },
        prs: [8, 9, 10, 11, 12].map((i) => `https://github.com/sample/app/pull/${i}`),
        children: [
          mk("a-explore", {
            agent_type: "Explore",
            description: "관련 파일 탐색",
            status: "Running",
            model: "claude-haiku-4-5",
            tokens: { input: 310, output: 8_200, cache_read: 410_000, cache_creation: 36_500 },
            activity: {
              tools: { Grep: 7, Read: 12, Glob: 2 },
              mcp: { github: { search_code: 3 } },
              skills: {},
              hooks: { PreToolUse: { ok: 20, failed: 1, blocked: 0 }, SubagentStart: { ok: 1, failed: 0, blocked: 0 } },
            },
          }),
          mk("a-plan", {
            agent_type: "Plan",
            description: "작업 순서 설계",
            model: "claude-opus-5-5",
            children: [
              mk("a-plan-1", { agent_type: "general-purpose", description: "초안 작성", status: "Running" }),
              mk("a-plan-2", { agent_type: "Explore", description: "예시 조사" }),
            ],
          }),
        ],
      }),
      mk("sample-b", {
        kind: "Session",
        title: "샘플 세션 B",
        status: "Ended",
        children: [mk("b-1", { agent_type: "general-purpose", description: "정리 작업", status: "Ended", orphan: true })],
      }),
      mk("sample-c", { kind: "Session", title: "샘플 세션 C", model: "claude-haiku-4-5", status: "Running", waiting: true, started_at: iso(8) }),
    ],
  };
}

function walk(nodes: Node[], f: (n: Node) => void): void {
  for (const n of nodes) {
    f(n);
    walk(n.children, f);
  }
}

/** 실행 중 노드 하나를 Done으로 바꾸고, 실행 중 세션에 새 자식을 붙인다. */
export function fakeTick(prev: Snapshot, seq: number): Update {
  const snap: Snapshot = structuredClone(prev);
  const running: Node[] = [];
  walk(snap.sessions, (n) => {
    if (n.kind === "Subagent" && n.status === "Running") running.push(n);
  });
  const done = running[0];
  if (done) {
    done.status = "Done" as Status;
    done.last_active_at = new Date().toISOString();
  }
  const parent = snap.sessions.find((s) => s.status === "Running");
  const id = `sample-new-${seq}`;
  parent?.children.push(
    mk(id, { agent_type: "Explore", description: `추가 탐색 ${seq}`, status: "Running", started_at: new Date().toISOString() }),
  );
  return { project: "C:/sample/preview-project", snapshot: snap, added: parent ? [id] : [] };
}

export const SAMPLE_PROJECT = "C:/sample/preview-project";

/** 브라우저 미리보기용 대화. */
export function sampleConversation(): Entry[] {
  const at = (sec: number) => new Date(Date.now() - 120_000 + sec * 1000).toISOString();
  const e = (kind: Entry["kind"], label: string, text: string, sec: number, error = false): Entry => ({
    at: at(sec),
    kind,
    label,
    text,
    error,
    truncated: false,
  });
  return [
    e("user", "", "로그인 흐름과 관련된 파일을 찾아서 정리해줘.", 0),
    e("assistant", "", "관련 파일을 찾아볼게요.", 2),
    e("tool_call", "Grep", "login|signIn", 3),
    e("tool_result", "Grep", "src/auth/login.ts\nsrc/auth/session.ts\nsrc/pages/Login.tsx", 4),
    e("tool_call", "mcp__github__search_code", "repo:sample login", 5),
    e("tool_result", "mcp__github__search_code", "권한이 없습니다.", 6, true),
    e("hook", "PreToolUse:Bash", "실패: exit 127", 7),
    e("compact", "", "컨텍스트 압축 367.2k → 70.7k", 8),
    e("assistant", "", "로그인은 src/auth/login.ts에서 시작해 session.ts로 세션을 만듭니다.\n화면은 Login.tsx입니다.", 9),
  ];
}
