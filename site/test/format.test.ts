import { describe, expect, it } from "vitest";
import { formatBytes, formatDate, formatElapsed } from "../lib/format";
import { LOCALES } from "../lib/locale";

describe("formatBytes", () => {
  it("1 KB 미만은 바이트", () => expect(formatBytes(416)).toBe("416 B"));
  it("MB는 소수 한 자리", () => {
    expect(formatBytes(4503522)).toBe("4.3 MB");
    expect(formatBytes(2080391)).toBe("2.0 MB");
    expect(formatBytes(83470840)).toBe("79.6 MB");
  });
  it("100 이상은 정수", () => expect(formatBytes(150 * 1024 * 1024)).toBe("150 MB"));
});

describe("formatDate", () => {
  it("UTC 기준으로 페이지 언어에 맞춘 날짜", () => {
    const dates = LOCALES.map((l) => formatDate("2026-12-21T23:40:00Z", l));
    expect(dates).toEqual([
      "2026년 12월 21일",
      "December 21, 2026",
      "2026年12月21日",
      "2026年12月21日",
      "21 de diciembre de 2026",
      "21 décembre 2026",
      "21. Dezember 2026",
    ]);
  });
});

describe("formatElapsed", () => {
  it("TUI와 같은 분·초 형식", () => {
    expect(formatElapsed(36)).toBe("0m 36s");
    expect(formatElapsed(722)).toBe("12m 02s");
  });
});
