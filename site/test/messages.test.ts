import { readFileSync } from "node:fs";
import { createTranslator } from "next-intl";
import { describe, expect, it } from "vitest";
import { LOCALES } from "../lib/locale";

type Tree = { [key: string]: string | Tree };

const read = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8")) as Tree;
const flat = (tree: Tree, prefix = ""): [string, string][] =>
  Object.entries(tree).flatMap(([k, v]) =>
    typeof v === "string" ? [[prefix + k, v] as [string, string]] : flat(v, `${prefix}${k}.`),
  );
const messages = Object.fromEntries(LOCALES.map((l) => [l, read(`../messages/${l}.json`)]));
const texts = Object.fromEntries(LOCALES.map((l) => [l, new Map(flat(messages[l]))]));

// 자리 표시({n}, {mac, select, …})와 태그(<b>, </b>). 이름은 소문자로 시작한다
const names = (text: string) => (text.match(/\{[a-z]\w*(?=[,}])|<\/?\w+>/g) ?? []).sort();

describe.each(LOCALES)("messages/%s.json", (locale) => {
  it("키, 자리 표시, 태그가 한국어와 같고 빈 문구가 없다", () => {
    expect([...texts[locale].keys()]).toEqual([...texts.ko.keys()]);
    for (const [key, text] of texts[locale]) {
      expect(names(text), key).toEqual(names(texts.ko.get(key) as string));
      expect(text.trim(), key).not.toBe("");
    }
  });

  it("모든 문구를 실제로 만들 수 있고, 태그가 글자로 남지 않는다", () => {
    const t = createTranslator({
      locale,
      messages: messages[locale],
      onError: (e) => {
        throw e;
      },
    }) as unknown as { markup: (key: string, values: object) => string };
    for (const [key, text] of texts[locale]) {
      const values: Record<string, unknown> = {};
      for (const name of names(text)) {
        if (name.startsWith("{")) values[name.slice(1)] = "1";
        else values[name.replace(/[</>]/g, "")] = (chunks: string) => chunks;
      }
      for (const mac of ["yes", "no"]) expect(t.markup(key, { ...values, mac }), key).not.toMatch(/[<>{}]/);
    }
  });

  it("한국어가 아닌 번역에 한글이 남아 있지 않다", () => {
    if (locale === "ko") return;
    // 언어 이름은 각 언어로 적는다
    for (const [key, text] of texts[locale]) expect(text.replaceAll("한국어", ""), key).not.toMatch(/[가-힣]/);
  });

  it("상태, 보기, 상세의 이름이 앱(locales)과 같다", () => {
    const app = read(`../../locales/${locale}.json`) as Record<string, string>;
    const same = {
      "term.running": "status.running",
      "term.done": "status.done",
      "term.ended": "status.ended",
      "term.all": "filter.all",
      "term.tree": "view.tree",
      "term.timeline": "view.timeline",
      "term.summary": "view.summary",
      "term.tools": "section.tools",
      "term.skills": "section.skills",
      "term.hooks": "section.hooks",
      "term.user": "conv.user",
    };
    for (const [site, key] of Object.entries(same)) expect(texts[locale].get(site), site).toBe(app[key]);
  });
});
