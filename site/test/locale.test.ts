import { describe, expect, it, vi } from "vitest";
import { LOCALES, keepPlace, pickLocale, saveLocale, savedLocale } from "../lib/locale";

describe("pickLocale", () => {
  it("브라우저 언어 가운데 지원하는 첫 언어를 고른다", () => {
    expect(pickLocale(["pt-BR", "ja-JP"])).toBe("ja");
    expect(pickLocale(["fr-CA", "ko"])).toBe("fr");
    expect(pickLocale(["DE"])).toBe("de");
  });

  it("중국어는 번체 환경도 간체로 보여준다", () => {
    for (const tag of ["zh-TW", "zh-Hant-HK", "zh-CN", "zh"]) expect(pickLocale([tag])).toBe("zh-CN");
  });

  it("맞는 언어가 없으면 영어", () => {
    expect(pickLocale([])).toBe("en");
    expect(pickLocale(["pt"])).toBe("en");
    // 앞부분이 겹치는 언어(콘칸어 kok, 에스토니아어 est)나 첫 글자만 같은 언어(필리핀어 fil)를 잘못 고르지 않는다
    expect(pickLocale(["kok-IN", "est", "fil-PH"])).toBe("en");
  });

  it("언어 목록의 순서는 앱과 같다", () => {
    expect(LOCALES).toEqual(["ko", "en", "ja", "zh-CN", "es", "fr", "de"]);
  });
});

describe("keepPlace", () => {
  it("물음표 뒤와 해시를 그대로 옮긴다", () => {
    expect(keepPlace("ja/", "https://x.io/Agentree/?a=1&b=%20#download")).toBe(
      "https://x.io/Agentree/ja/?a=1&b=%20#download",
    );
    expect(keepPlace("../zh-CN/", "https://x.io/Agentree/ko/#faq")).toBe("https://x.io/Agentree/zh-CN/#faq");
    expect(keepPlace("en/", "https://x.io/Agentree/index.html")).toBe("https://x.io/Agentree/en/");
  });
});

describe("고른 언어 저장", () => {
  it("저장한 언어를 다시 읽고, 모르는 값은 무시한다", () => {
    const store = new Map<string, string>();
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
    });
    expect(savedLocale()).toBeNull();
    saveLocale("de");
    expect(savedLocale()).toBe("de");
    for (const k of store.keys()) store.set(k, "xx");
    expect(savedLocale()).toBeNull();
    vi.unstubAllGlobals();
  });

  it("저장소를 쓸 수 없어도 오류가 나지 않는다", () => {
    const denied = () => {
      throw new Error("denied");
    };
    vi.stubGlobal("localStorage", { getItem: denied, setItem: denied });
    expect(() => saveLocale("de")).not.toThrow();
    expect(savedLocale()).toBeNull();
    vi.unstubAllGlobals();
  });
});
