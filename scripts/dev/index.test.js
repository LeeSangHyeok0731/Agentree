const test = require("node:test");
const assert = require("node:assert/strict");
const { TARGETS, parseArgs } = require("./index.js");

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

// 모든 주소에 열면 Windows 방화벽이 Node.js를 허용할지 묻는다
test("사이트는 이 컴퓨터에서만 열리게 띄운다", () => {
  const [, args] = TARGETS.website.command();
  assert.equal(args[args.indexOf("-H") + 1], "127.0.0.1");
  assert.match(require("../../site/package.json").scripts.dev, /-H 127\.0\.0\.1/);
});
