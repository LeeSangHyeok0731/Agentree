const test = require("node:test");
const assert = require("node:assert/strict");
const { parseArgs } = require("./index.js");

test("고른 것만 실행한다", () => {
  assert.deepEqual(parseArgs(["--app", "--website"]), { targets: ["website", "app"], tuiArgs: [] });
});

test("-- 뒤는 TUI 인자로 넘긴다", () => {
  assert.deepEqual(parseArgs(["--tui", "--", "--all", "C:/p"]), { targets: ["tui"], tuiArgs: ["--all", "C:/p"] });
});

test("모르는 옵션, 빈 선택, TUI 없는 TUI 인자는 오류", () => {
  assert.match(parseArgs(["--web"]).error, /--web/);
  assert.ok(parseArgs([]).error);
  assert.ok(parseArgs(["--app", "--", "--all"]).error);
});
