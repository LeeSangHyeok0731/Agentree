const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { clean, measure } = require("./index.js");

function fixture(t, { tag = true } = {}) {
  const target = fs.mkdtempSync(path.join(os.tmpdir(), "clean-target-"));
  t.after(() => fs.rmSync(target, { recursive: true, force: true }));
  const write = (file, size = 100) => {
    fs.mkdirSync(path.dirname(path.join(target, file)), { recursive: true });
    fs.writeFileSync(path.join(target, file), "x".repeat(size));
  };
  if (tag) write("CACHEDIR.TAG", 1);
  write("debug/deps/a.rlib");
  write("release/agentree.exe");
  write("release/bundle/nsis/setup.exe");
  write("dev/website.log");
  const has = (file) => fs.existsSync(path.join(target, file));
  return { target, write, has };
}

const idle = () => false;

test("한도를 넘으면 설치 파일과 로그만 남기고 비운다", (t) => {
  const { target, has } = fixture(t);
  assert.deepEqual(clean(target, { limit: 150, busy: idle }), { status: "cleaned", failed: [] });
  assert.ok(!has("debug") && !has("release/agentree.exe") && !has(".trash"));
  assert.ok(has("release/bundle/nsis/setup.exe") && has("dev/website.log") && has("CACHEDIR.TAG"));
});

test("한도 안이면 그대로 둔다 (남기는 파일은 세지 않는다)", (t) => {
  const { target, has } = fixture(t);
  assert.equal(clean(target, { limit: 200, busy: idle }).status, "ok");
  assert.ok(has("debug/deps/a.rlib"));
});

test("빌드 중이면 비우지 않는다", (t) => {
  const { target, has } = fixture(t);
  assert.equal(clean(target, { limit: 150, busy: () => true }).status, "busy");
  assert.ok(has("debug/deps/a.rlib"));
});

test("Cargo 폴더가 아니거나 없으면 손대지 않는다", (t) => {
  const { target, has } = fixture(t, { tag: false });
  assert.equal(clean(target, { limit: 0, busy: idle }).status, "none");
  assert.ok(has("debug/deps/a.rlib"));
  assert.equal(clean(path.join(target, "nope"), { limit: 0, busy: idle }).status, "none");
});

test("지난번에 지우다 만 것을 마저 지운다", (t) => {
  const { target, write, has } = fixture(t);
  write(".trash/run-1/0/old.rlib", 1000);
  assert.equal(clean(target, { limit: 200, busy: idle }).status, "ok");
  assert.ok(!has(".trash"));
});

test("하드 링크는 한 번만 센다", (t) => {
  const { target } = fixture(t);
  fs.linkSync(path.join(target, "debug/deps/a.rlib"), path.join(target, "debug/a.rlib"));
  assert.equal(measure(target, ["debug"], 1000), 100);
});
