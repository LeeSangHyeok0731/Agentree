import { describe, expect, it } from "vitest";
import { headerHtml, pickHtml, statusHtml } from "../src/render";
import { newView } from "../src/view";

const empty = () => newView({ sessions: [], warnings: 2 }, true);

describe("폴더 선택 표시", () => {
  it("폴더가 없으면 헤더에 '폴더 선택', 있으면 마지막 두 단계를 보여준다", () => {
    expect(headerHtml("", empty(), false)).toContain("📁 폴더 선택");
    const h = headerHtml(["C:", "Users", "me", "work", "proj"].join(String.fromCharCode(92)), empty(), false);
    expect(h).toContain("📁 work/proj");
    expect(h).toContain('id="btn-folder"');
  });

  it("안내 화면에 폴더 선택 버튼이 있다", () => {
    expect(pickHtml()).toContain('id="btn-pick"');
  });

  it("오류가 있으면 경고 수 대신 오류를 보여준다", () => {
    expect(statusHtml(empty())).toContain("경고 2");
    const s = statusHtml(empty(), "폴더를 열지 못했습니다: <x>");
    expect(s).toContain('class="error"');
    expect(s).toContain("&#60;x&#62;");
    expect(s).not.toContain("경고 2");
    expect(s).toContain("o 폴더");
  });
});
