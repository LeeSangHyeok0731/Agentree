// 헤더의 ⚙ 하나로 여는 설정 창.
import { afterEach, describe, expect, it } from "vitest";
import { LANGS, setLang } from "../src/i18n";
import { rememberMode, savedMode } from "../src/remembered";
import { headerHtml, helpHtml, settingsHtml } from "../src/render";
import { sampleSnapshot } from "../src/sample";
import { newView, openLangMenu } from "../src/view";

afterEach(() => setLang("ko"));

const view = () => newView(sampleSnapshot(), true);
const text = (html: string) => html.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ");
/** 지금 고른 것으로 표시된 단추의 글자. */
const on = (html: string) => [...html.matchAll(/aria-pressed="true"[^>]*>([^<]*)</g)].map((m) => m[1]);

describe("헤더", () => {
  it("폴더와 설정 단추만 있고, 설정이 열렸는지 알린다", () => {
    const ids = (h: string) => [...h.matchAll(/<button id="([^"]*)"/g)].map((m) => m[1]);
    expect(ids(headerHtml("C:/p"))).toEqual(["btn-folder", "btn-settings"]);
    expect(headerHtml("C:/p")).toMatch(/id="btn-settings"[^>]*aria-label="설정 \(s\)"[^>]*aria-expanded="false"/);
    expect(headerHtml("C:/p", true)).toMatch(/id="btn-settings"[^>]*aria-expanded="true"/);
  });
});

describe("설정 창", () => {
  it("지금 고른 값을 표시한다", () => {
    const v = view();
    expect(on(settingsHtml("C:/p", v, false, ""))).toEqual(["트리", "활성만", "이 폴더"]);
    v.mode = "timeline";
    v.activeOnly = false;
    expect(on(settingsHtml("*", v, true, ""))).toEqual(["타임라인", "전체", "모든 프로젝트", "켜짐"]);
    // 아직 연 폴더가 없으면 어느 범위도 아니다
    expect(on(settingsHtml("", v, false, ""))).toEqual(["타임라인", "전체"]);
  });

  it("헤더에 있던 기능이 키와 함께 모두 있다", () => {
    const h = settingsHtml("C:/p", view(), false, "1.2.3");
    expect([...h.matchAll(/<kbd>(.)<\/kbd>/g)].map((m) => m[1])).toEqual(["v", "a", "p", "n", "g", "t", "c"]);
    for (const id of ["btn-notify", "btn-lang", "btn-pip", "btn-check"]) expect(h).toContain(`id="${id}"`);
    expect(text(h)).toContain("한국어");
    expect(text(h)).toContain("v1.2.3");
  });

  it("언어 목록이 열렸는지 알린다", () => {
    const v = view();
    expect(settingsHtml("C:/p", v, false, "")).toMatch(/id="btn-lang"[^>]*aria-expanded="false"/);
    openLangMenu(v);
    expect(settingsHtml("C:/p", v, false, "")).toMatch(/id="btn-lang"[^>]*aria-expanded="true"/);
  });

  it("모든 언어에 문구가 있다", () => {
    for (const { code, name } of LANGS) {
      setLang(code);
      const h = settingsHtml("C:/p", view(), false, "1.2.3") + headerHtml("C:/p");
      expect(h).not.toContain("undefined");
      expect(h).toContain(name);
      if (code !== "ko") expect(h).not.toMatch(/\p{Script=Hangul}/u);
    }
  });

  it("도움말에 설정 키가 있다", () => {
    expect(helpHtml()).toContain("<dt>s</dt>");
  });
});

describe("보기 방식 기억하기", () => {
  it("고른 보기로 시작하고, 모르는 값이면 트리로 시작한다", () => {
    const saved = new Map<string, string>();
    const s = { getItem: (k: string) => saved.get(k) ?? null, setItem: (k: string, v: string) => void saved.set(k, v) };
    expect(savedMode(s)).toBe("tree");
    rememberMode("timeline", s);
    expect(savedMode(s)).toBe("timeline");
    for (const k of saved.keys()) saved.set(k, "toString");
    expect(savedMode(s)).toBe("tree");
  });
});
