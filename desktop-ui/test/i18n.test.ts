// 언어를 바꿨을 때의 화면 문구. 다른 테스트는 모두 처음 언어인 한국어를 쓴다.
import { afterEach, describe, expect, it } from "vitest";
import ko from "../../locales/ko.json";
import page from "../index.html?raw";
import { activitySections, formatCost, nodeTitle, statusLabel, tokenLine } from "../src/format";
import { LANGS, isLang, lang, setLang, t, type Key } from "../src/i18n";
import { pipHtml } from "../src/pip";
import { conversationHtml, detailHtml, headerHtml, helpHtml, pickHtml, statusHtml, treeHtml, updateBarHtml } from "../src/render";
import { sampleSnapshot } from "../src/sample";
import type { Node, UpdateState } from "../src/types";
import { newView, type Mode } from "../src/view";

afterEach(() => setLang("ko"));

const node = (over: Partial<Node> = {}): Node => ({
  id: "s", kind: "Session", model: null, model_history: [], title: null, agent_type: null, description: null,
  status: "Running", started_at: null, last_active_at: null, orphan: false, children: [], ...over,
});
const tokens = { input: 10, output: 1500, cache_read: 0, cache_creation: 0 };

describe("번역", () => {
  it("처음에는 한국어이고, 목록은 core와 같은 순서다", () => {
    expect(lang()).toBe("ko");
    expect(LANGS.map((l) => [l.code, l.name])).toEqual([
      ["ko", "한국어"],
      ["en", "English"],
      ["ja", "日本語"],
      ["zh-CN", "简体中文"],
      ["es", "Español"],
      ["fr", "Français"],
      ["de", "Deutsch"],
    ]);
    const titles = LANGS.map(({ code }) => (setLang(code), t("lang.title")));
    expect(titles).toEqual(["언어", "Language", "言語", "语言", "Idioma", "Langue", "Sprache"]);
  });

  it("지원하는 코드만 언어로 본다", () => {
    for (const { code } of LANGS) expect(isLang(code)).toBe(true);
    for (const bad of ["", "xx", "zh", "KO", "toString"]) expect(isLang(bad)).toBe(false);
  });

  it("자리 표시를 한 번만 바꾸고, 값에 든 {…}와 $는 그대로 둔다", () => {
    expect(t("conv.hook_detail", { what: "{detail}", detail: "$& $1" })).toBe("{detail}: $& $1");
    expect(t("conv.hook_detail", { what: "a" })).toBe("a: {detail}");
    expect(t("cost.partial", { usd: "15.38" })).toBe("API 기준 $15.38 이상");
  });

  it("상태, 비용, 토큰, 활동 묶음, 이름이 고른 언어로 바뀐다", () => {
    setLang("en");
    expect(statusLabel(node({ waiting: true }))).toBe("Waiting for input");
    expect(formatCost({ usd: 15.38, partial: true })).toBe("API rate: $15.38+");
    expect(formatCost({ usd: 15.38, partial: false })).toBe("API rate: $15.38");
    expect(tokenLine(tokens)).toBe("Input 10 · Output 1.5k · Cache read 0 · Cache write 0");
    const tools = Object.fromEntries(["a", "b", "c", "d", "e", "f"].map((k) => [k, 1]));
    const hooks = { Stop: { ok: 1, failed: 2, blocked: 1 } };
    const sections = activitySections({ tools, mcp: {}, skills: {}, hooks });
    expect(sections.map((s) => s.label)).toEqual(["Tools", "Hooks"]);
    expect(sections[0]!.rows.at(-1)!.name).toBe("Others: 2");
    expect(sections[1]!.rows[0]!.bad).toBe("failed 2, blocked 1");
    expect(nodeTitle(node())).toBe("Session");
    expect(nodeTitle(node({ kind: "Subagent" }))).toBe("Subagent");
  });
});

/** 화면이 그리는 모든 상태. 번역하지 않는 값(제목, 설명)은 한글이 없는 것으로 넣는다. */
function screens(): string[] {
  const child = node({ id: "a", kind: "Subagent", tokens });
  const activity = {
    tools: { a: 1, b: 1, c: 1, d: 1, e: 1, f: 1 },
    mcp: { m: { x: 1 } },
    skills: { s: 1 },
    hooks: { Stop: { ok: 1, failed: 1, blocked: 1 } },
  };
  const prs = [1, 2, 3, 4].map((i) => `https://github.com/o/r/pull/${i}`);
  const session = node({
    project: "C:/p", tokens, context: 1000, activity, prs, orphan: true, model_history: ["claude-a-1", "claude-a-2"],
    cost: { usd: 1, partial: true }, children: [child],
  });
  const out: string[] = [];
  const empty = { sessions: [], warnings: 2 };
  for (const mode of ["tree", "topdown", "timeline", "summary"] as Mode[]) {
    const v = newView({ sessions: [session], warnings: 2 }, false);
    v.mode = mode;
    out.push(treeHtml(v, 0), headerHtml("C:/p", v), detailHtml(v, 0));
    v.prsOpen.add("s");
    out.push(detailHtml(v, 0), detailHtml(v, 0, new Map(prs.map((u) => [u, null])), prs[0]));
    v.selected = "a";
    out.push(detailHtml(v, 0));
  }
  const lone = newView({ sessions: [node()], warnings: 0 }, true);
  lone.mode = "summary";
  out.push(treeHtml(lone, 0));
  const ended = newView({ sessions: [node({ status: "Ended" })], warnings: 0 }, true);
  out.push(treeHtml(ended, 0), treeHtml(newView(empty, true), 0), treeHtml(newView(empty, true), 0, true));
  out.push(headerHtml("", newView(empty, true)), headerHtml("*", newView(empty, true)), pickHtml(true), pickHtml(false), statusHtml(newView(empty, true)));
  out.push(helpHtml(), pipHtml(empty, 0), pipHtml({ sessions: [session], warnings: 0 }, 0));
  const updates: UpdateState[] = [
    { kind: "available", version: "1.2.3" },
    { kind: "downloading", percent: null },
    { kind: "downloading", percent: 42 },
    { kind: "installing" },
    { kind: "error", message: "x" },
    { kind: "checking" },
    { kind: "latest", version: "1.2.3" },
    { kind: "check-error", message: "x" },
    { kind: "disabled" },
  ];
  out.push(...updates.map(updateBarHtml));
  const e = { at: null, label: "Bash", text: "", error: false, truncated: true };
  out.push(conversationHtml(null), conversationHtml([]));
  out.push(conversationHtml([{ ...e, kind: "user" }, { ...e, kind: "tool_result" }, { ...e, kind: "hook" }]));
  return out;
}

describe("모든 언어의 화면", () => {
  for (const { code } of LANGS) {
    it(`${code}: 빠진 문구와 바뀌지 않은 자리 표시가 없다`, () => {
      setLang(code);
      for (const html of screens()) {
        expect(html).not.toBe("");
        expect(html).not.toContain("undefined");
        expect(html).not.toMatch(/[{}]/);
        if (code !== "ko") expect(html).not.toMatch(/\p{Script=Hangul}/u);
      }
    });
  }

  it("번역에 넣은 값도 이스케이프한다", () => {
    setLang("fr");
    const v = newView(sampleSnapshot(), false);
    expect(headerHtml('C:/<b>"', v)).not.toContain("<b>");
    expect(updateBarHtml({ kind: "error", message: "<img>" })).not.toContain("<img>");
    expect(updateBarHtml({ kind: "available", version: "<img>" })).not.toContain("<img>");
    expect(updateBarHtml({ kind: "latest", version: "<img>" })).not.toContain("<img>");
    expect(updateBarHtml({ kind: "check-error", message: "<img>" })).not.toContain("<img>");
  });
});

describe("index.html", () => {
  it("고정 문구는 번역 키로만 적는다", () => {
    const html = page.replace(/<!--.*?-->/gs, "");
    expect(html).not.toMatch(/\p{Script=Hangul}/u);
    const keys = [...html.matchAll(/data-t(?:-title|-label|-placeholder)?="([^"]*)"/g)].map((m) => m[1] as Key);
    expect(keys.length).toBeGreaterThan(0);
    for (const key of keys) expect(Object.hasOwn(ko, key), key).toBe(true);
  });
});
