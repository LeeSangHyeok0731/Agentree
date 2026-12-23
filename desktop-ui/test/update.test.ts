import { describe, expect, it } from "vitest";
import { updateBarHtml } from "../src/render";

describe("업데이트 막대", () => {
  it("새 버전이 없으면 비어 있다", () => {
    expect(updateBarHtml({ kind: "none" })).toBe("");
  });

  it("새 버전이 있으면 버전과 업데이트 버튼을 보여준다", () => {
    const h = updateBarHtml({ kind: "available", version: "0.3.0" });
    expect(h).toContain("새 버전 0.3.0");
    expect(h).toContain('id="btn-update"');
  });

  it("내려받는 중에는 비율을 보여주고 버튼은 없다", () => {
    const h = updateBarHtml({ kind: "downloading", percent: 42 });
    expect(h).toContain("42%");
    expect(h).not.toContain("btn-update");
    expect(updateBarHtml({ kind: "downloading", percent: null })).toContain("내려받는 중");
  });

  it("설치 중 안내를 보여준다", () => {
    expect(updateBarHtml({ kind: "installing" })).toContain("설치하는 중");
  });

  it("확인 중, 최신, 확인 실패를 보여준다", () => {
    expect(updateBarHtml({ kind: "checking" })).toContain("확인 중");
    const latest = updateBarHtml({ kind: "latest", version: "0.3.2" });
    expect(latest).toContain("최신 버전입니다 (0.3.2)");
    expect(latest).not.toContain("btn-update");
    const failed = updateBarHtml({ kind: "check-error", message: "<offline>" });
    expect(failed).toContain("&#60;offline&#62;");
    expect(failed).toContain('id="btn-recheck"');
    expect(failed).not.toContain("btn-update");
  });

  it("환경 변수로 껐으면 그렇다고 알린다", () => {
    const h = updateBarHtml({ kind: "disabled" });
    expect(h).toContain("AGENTREE_NO_UPDATE");
    expect(h).not.toContain("button");
  });

  it("실패하면 이유를 이스케이프해 보여주고 다시 시도할 수 있다", () => {
    const h = updateBarHtml({ kind: "error", message: "<net>" });
    expect(h).toContain("&#60;net&#62;");
    expect(h).toContain('id="btn-update"');
  });
});
