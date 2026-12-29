import { describe, expect, it } from "vitest";
import { CHECK_EVERY_MS, CHECK_RETRY_MS, afterCheck, nextCheck } from "../src/updates";

describe("켜 둔 동안의 업데이트 확인", () => {
  it("TUI처럼 6시간마다 확인한다", () => {
    expect(CHECK_EVERY_MS).toBe(6 * 60 * 60 * 1000);
    expect(nextCheck(1000, true)).toBe(1000 + CHECK_EVERY_MS);
  });

  // 잠자기에서 막 깨면 네트워크가 아직 없다. 그대로 6시간을 기다리면 새 버전을 늦게 안다
  it("확인하지 못했으면 더 일찍 다시 해 본다", () => {
    expect(nextCheck(1000, false)).toBe(1000 + CHECK_RETRY_MS);
    expect(CHECK_RETRY_MS).toBeLessThan(CHECK_EVERY_MS);
  });

  it("새 버전을 찾으면 알린다", () => {
    const found = { kind: "available", version: "1.2.0" } as const;
    expect(afterCheck({ kind: "none" }, "1.2.0")).toEqual(found);
    expect(afterCheck({ kind: "available", version: "1.1.0" }, "1.2.0")).toEqual(found);
    expect(afterCheck({ kind: "checking" }, "1.2.0")).toEqual(found);
  });

  // 확인하는 사이에 업데이트 버튼을 눌렀을 수 있다
  it("내려받거나 설치하는 중이면 진행 표시를 덮지 않는다", () => {
    expect(afterCheck({ kind: "downloading", percent: 40 }, "1.2.0")).toBeNull();
    expect(afterCheck({ kind: "installing" }, "1.2.0")).toBeNull();
  });
});
