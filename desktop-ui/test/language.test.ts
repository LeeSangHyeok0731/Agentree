// 언어 목록(🌐, g)과 고른 언어를 앱에 알리는 일.
import { afterEach, describe, expect, it } from "vitest";
import { LANGS, changeLang, lang, setLang, t } from "../src/i18n";
import { headerHtml, helpHtml, langMenuHtml, treeHtml } from "../src/render";
import { fakeTick, sampleSnapshot } from "../src/sample";
import { applyUpdate, langMenuKey, newView, openLangMenu, showProject } from "../src/view";

afterEach(() => setLang("ko"));

const view = () => newView(sampleSnapshot(), false);
const options = (html: string) => html.match(/<div [^>]*role="option".*?<\/div>/g) ?? [];

describe("언어 목록", () => {
  it("언어를 각 언어 이름으로 보여주고 지금 언어를 표시한다", () => {
    setLang("ja");
    const v = view();
    expect(langMenuHtml(v)).toBe("");
    openLangMenu(v);
    const list = options(langMenuHtml(v));
    expect(list.map((o) => o.replace(/<[^>]+>|✓/g, ""))).toEqual(LANGS.map((l) => l.name));
    expect(list.map((o) => o.includes("✓"))).toEqual(LANGS.map((l) => l.code === "ja"));
    expect(list.map((o) => o.includes('aria-selected="true"'))).toEqual(LANGS.map((l) => l.code === "ja"));
    // 처음 선택 위치는 지금 언어다
    expect(list.map((o) => o.includes('class="sel"'))).toEqual(LANGS.map((l) => l.code === "ja"));
  });

  it("키로 옮기고, 끝에서 멈추고, 고른 언어를 돌려주며 닫는다", () => {
    const v = view();
    openLangMenu(v);
    expect(langMenuKey(v, "ArrowUp")).toBeNull();
    expect(v.langMenu).toBe(0);
    langMenuKey(v, "ArrowDown");
    langMenuKey(v, "j");
    expect(v.langMenu).toBe(2);
    langMenuKey(v, "k");
    expect(v.langMenu).toBe(1);
    langMenuKey(v, "End");
    langMenuKey(v, "ArrowDown");
    expect(v.langMenu).toBe(6);
    langMenuKey(v, "Home");
    expect(v.langMenu).toBe(0);
    langMenuKey(v, "ArrowDown");
    // 고르기 전에는 언어가 그대로다
    expect(lang()).toBe("ko");
    expect(langMenuKey(v, "Enter")).toBe("en");
    expect(v.langMenu).toBeNull();
    openLangMenu(v);
    expect(langMenuKey(v, " ")).toBe("ko");
  });

  it("Esc, q, g, Tab은 고르지 않고 닫고, 다른 단축키는 듣지 않는다", () => {
    for (const key of ["Escape", "q", "g", "Tab"]) {
      const v = view();
      openLangMenu(v);
      expect(langMenuKey(v, key)).toBeNull();
      expect(v.langMenu, key).toBeNull();
    }
    const v = view();
    openLangMenu(v);
    for (const key of ["a", "v", "t", "?", "ArrowLeft"]) expect(langMenuKey(v, key)).toBeNull();
    expect(v.langMenu).toBe(0);
    expect(v.mode).toBe("tree");
  });

  it("연 채로 트리가 바뀌거나 다른 폴더로 옮겨도 열려 있고 선택도 그대로다", () => {
    const v = view();
    openLangMenu(v);
    langMenuKey(v, "End");
    const menu = langMenuHtml(v);
    const tree = treeHtml(v, 0);
    applyUpdate(v, fakeTick(v.snapshot, 1), 0);
    expect(treeHtml(v, 0)).not.toBe(tree);
    expect(langMenuHtml(v)).toBe(menu);
    v.mode = "summary";
    const moved = showProject(v, { sessions: [], warnings: 0 });
    expect(langMenuHtml(moved)).toBe(menu);
    expect([moved.mode, moved.activeOnly, moved.selected]).toEqual(["summary", false, null]);
  });

  it("🌐 버튼은 이름이 있고 열린 상태를 알린다", () => {
    const v = view();
    expect(headerHtml("C:/p", v)).toMatch(/id="btn-lang"[^>]*aria-label="언어 고르기 \(g\)"[^>]*aria-expanded="false"/);
    openLangMenu(v);
    expect(headerHtml("C:/p", v)).toMatch(/id="btn-lang"[^>]*aria-expanded="true"/);
  });

  it("도움말에 언어 키가 있다", () => {
    expect(helpHtml()).toContain("<dt>g</dt><dd>화면에 쓰는 언어를 고릅니다.</dd>");
    setLang("de");
    expect(helpHtml()).toContain("<dt>g</dt><dd>Anzeigesprache wählen.</dd>");
  });
});

describe("언어 바꾸기", () => {
  /** 앱을 흉내 낸다. saves가 false면 바꾸기만 하고 저장에 실패한다. */
  function app(saves: boolean) {
    let current = "ko";
    const calls: string[] = [];
    const call = async (cmd: string, args?: { code: string }): Promise<unknown> => {
      calls.push(cmd);
      if (cmd === "get_language") return current;
      if (!LANGS.some((l) => l.code === args!.code)) throw "모르는 언어";
      current = args!.code;
      if (!saves) throw "Language not saved: x";
      return null;
    };
    return { call, calls };
  }

  it("저장하면 오류 없이 바뀐다", async () => {
    const { call, calls } = app(true);
    const done = changeLang("en", call);
    // 앱의 답을 기다리지 않고 바로 바뀐다
    expect(t("status.done")).toBe("Done");
    expect(await done).toBeNull();
    expect(lang()).toBe("en");
    expect(calls).toEqual(["set_language"]);
  });

  it("저장하지 못해도 바뀐 언어를 쓰고 이유를 돌려준다", async () => {
    expect(await changeLang("en", app(false).call)).toBe("Language not saved: x");
    expect(lang()).toBe("en");
  });

  it("앱이 바꾸지 않았으면 앱의 언어로 돌아간다", async () => {
    const call = async (cmd: string) => {
      if (cmd === "get_language") return "ko";
      throw "Unsupported language: en";
    };
    expect(await changeLang("en", call)).toBe("Unsupported language: en");
    expect(lang()).toBe("ko");
  });

  it("앱에 언어를 물을 수 없으면 고른 언어를 그대로 쓴다", async () => {
    const call = async () => {
      throw "ipc";
    };
    expect(await changeLang("fr", call)).toBe("ipc");
    expect(lang()).toBe("fr");
  });

  it("연달아 고르면 마지막 언어가 남고, 앞선 실패는 덮어쓰지 않는다", async () => {
    let fail: (reason: string) => void = () => {};
    const slow = (cmd: string) =>
      cmd === "get_language" ? Promise.resolve("en") : new Promise<unknown>((_, reject) => (fail = reject));
    const first = changeLang("en", slow);
    const second = changeLang("de", app(true).call);
    fail("late");
    expect(await first).toBeNull();
    expect(await second).toBeNull();
    expect(lang()).toBe("de");
  });
});
