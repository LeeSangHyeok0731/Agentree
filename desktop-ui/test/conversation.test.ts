import { describe, expect, it } from "vitest";
import { nodeTitle } from "../src/format";
import { RESULT_LINES, conversationHtml, detailHtml, markHtml } from "../src/render";
import { sampleSnapshot } from "../src/sample";
import type { Entry, Node } from "../src/types";
import { newView } from "../src/view";

const e = (kind: Entry["kind"], label: string, text: string, error = false): Entry => ({
  at: null,
  kind,
  label,
  text,
  error,
  truncated: false,
});

describe("대화 보기", () => {
  it("읽는 중, 오류, 빈 대화를 안내한다", () => {
    expect(conversationHtml(null)).toContain("읽는 중");
    expect(conversationHtml("기록 파일을 찾지 못했습니다.")).toContain('class="empty error"');
    expect(conversationHtml([])).toContain("대화 내용이 없습니다.");
  });

  it("지시, 답, 도구 호출과 결과, 훅, 중단을 그린다", () => {
    const html = conversationHtml([
      e("user", "", "파일 <찾아줘>"),
      e("assistant", "", "찾아볼게요."),
      e("tool_call", "Bash", "ls -la\nsecond line"),
      e("tool_result", "Bash", "권한 없음", true),
      e("hook", "PreToolUse:Bash", "실패: exit 127", true),
      e("interrupt", "", "사용자가 중단함"),
    ]);
    expect(html).toContain("▶ 지시");
    expect(html).toContain("파일 &#60;찾아줘&#62;");
    expect(html).toContain("◆ Claude");
    expect(html).toContain("⚙ Bash");
    expect(html).toContain("ls -la");
    expect(html).not.toContain("second line");
    expect(html).toContain('class="result err"');
    expect(html).toContain("⚠ 훅 PreToolUse:Bash 실패: exit 127");
    expect(html).toContain("⏹ 사용자가 중단함");
  });

  it("찾는 글자를 대소문자 없이 표시하고 이스케이프를 지킨다", () => {
    expect(markHtml("<b>Foo foo</b>", "FOO")).toBe("&#60;b&#62;<mark>Foo</mark> <mark>foo</mark>&#60;/b&#62;");
    expect(markHtml("a.b axb", "a.b")).toBe("<mark>a.b</mark> axb");
    expect(markHtml("a<b", "<")).toBe("a<mark>&#60;</mark>b");
    expect(markHtml("x&y", "38")).toBe("x&#38;y");
    expect(markHtml("(a) [b] \\ / {c}", "[b] \\ / {")).toContain("<mark>[b] \\ / {</mark>");
    expect(markHtml("x", "")).toBe("x");
    const html = conversationHtml([e("tool_call", "Bash", "ls"), e("tool_result", "Bash", "bash.txt")], "bash");
    expect(html.match(/<mark>/g)).toHaveLength(2);
  });

  it("압축한 자리를 표시한다", () => {
    expect(conversationHtml([e("compact", "", "컨텍스트 압축 367.1k → 70.7k")])).toContain('<div class="compact">컨텍스트 압축 367.1k → 70.7k</div>');
  });

  it("생략된 앞부분을 안내한다", () => {
    const html = conversationHtml([e("omitted", "", "앞의 항목 3개는 생략했습니다."), e("user", "", "hi")]);
    expect(html).toContain('class="omitted"');
    expect(html).toContain("앞의 항목 3개는 생략했습니다.");
  });

  it("긴 도구 결과는 몇 줄만 보이고 잘림을 표시한다", () => {
    const text = Array.from({ length: 20 }, (_, i) => `r${i}`).join("\n");
    const html = conversationHtml([e("tool_result", "Bash", text)]);
    expect(html).toContain(`r${RESULT_LINES - 1}`);
    expect(html).not.toContain(`r${RESULT_LINES}\n`);
    expect(html).toContain("잘림");
  });

  it("상세 패널에 대화 보기 버튼이 있다", () => {
    expect(detailHtml(newView(sampleSnapshot(), false), Date.now())).toContain('id="btn-conv"');
  });

  it("nodeTitle은 TUI와 같은 이름을 쓴다", () => {
    const base = { kind: "Subagent", title: null, agent_type: null, description: null } as unknown as Node;
    expect(nodeTitle({ ...base, agent_type: "Explore", description: "탐색" })).toBe("Explore — 탐색");
    expect(nodeTitle({ ...base, description: "탐색" })).toBe("탐색");
    expect(nodeTitle(base)).toBe("서브에이전트");
    expect(nodeTitle({ ...base, kind: "Session" })).toBe("세션");
  });
});
