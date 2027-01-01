import { describe, expect, it } from "vitest";
import { headerHtml } from "../src/render";
import { ALL_KEY, NOTIFY_KEY, isOn, remember } from "../src/remembered";
import { newView } from "../src/view";

function storage(): Pick<Storage, "getItem" | "setItem"> {
  const saved = new Map<string, string>();
  return { getItem: (k) => saved.get(k) ?? null, setItem: (k, v) => void saved.set(k, v) };
}

describe("앱에서 켜고 끈 것 기억하기", () => {
  it("처음에는 꺼져 있다", () => {
    expect(isOn(ALL_KEY, storage())).toBe(false);
  });

  it("전체 보기와 알림을 따로 기억한다", () => {
    const s = storage();
    remember(ALL_KEY, true, s);
    expect([isOn(ALL_KEY, s), isOn(NOTIFY_KEY, s)]).toEqual([true, false]);
    remember(ALL_KEY, false, s);
    expect(isOn(ALL_KEY, s)).toBe(false);
  });

  it("이전 버전이 저장한 알림을 그대로 읽는다", () => {
    const s = storage();
    s.setItem("notify", "1");
    expect(isOn(NOTIFY_KEY, s)).toBe(true);
  });

  it("전체 보기 버튼에도 키를 적는다", () => {
    const h = headerHtml("C:/p", newView({ sessions: [], warnings: 0 }, false));
    expect(h).toMatch(/id="btn-active"[^>]*title="[^"]*\(a\)"/);
  });
});
