const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { clean, currentVersions } = require("./index.js");

const NOW = { app: "0.8.1", rust: "1.100.1" };

function fixture(t, { tag = true, last } = {}) {
  const target = fs.mkdtempSync(path.join(os.tmpdir(), "clean-target-"));
  t.after(() => fs.rmSync(target, { recursive: true, force: true }));
  const write = (file, text = "x") => {
    fs.mkdirSync(path.dirname(path.join(target, file)), { recursive: true });
    fs.writeFileSync(path.join(target, file), text);
  };
  if (tag) write("CACHEDIR.TAG");
  if (last) write(".agentree-versions.json", JSON.stringify(last));
  write("debug/deps/a.rlib");
  write("release/agentree.exe");
  write("release/bundle/nsis/setup.exe");
  write("dev/website.log");
  const has = (file) => fs.existsSync(path.join(target, file));
  let calls = 0;
  const run = (busy = false) => clean(target, NOW, { busy: () => busy, crates: () => calls++ }).status;
  return { write, has, run, calls: () => calls };
}

test("앱 버전이 바뀌면 우리 크레이트만 한 번 지운다", (t) => {
  const f = fixture(t, { last: { ...NOW, app: "0.8.0" } });
  assert.equal(f.run(), "crates");
  assert.equal(f.run(), "same");
  assert.equal(f.calls(), 1);
  assert.ok(f.has("debug/deps/a.rlib"));
});

test("Rust 버전이 바뀌면 설치 파일과 로그만 남기고 비운다", (t) => {
  const f = fixture(t, { last: { ...NOW, rust: "1.100.0" } });
  assert.equal(f.run(), "all");
  assert.ok(!f.has("debug") && !f.has("release/agentree.exe") && !f.has(".trash"));
  assert.ok(f.has("release/bundle/nsis/setup.exe") && f.has("dev/website.log") && f.has("CACHEDIR.TAG"));
  assert.equal(f.run(), "same");
});

test("처음에는 버전만 적어 둔다", (t) => {
  const f = fixture(t);
  assert.equal(f.run(), "first");
  assert.ok(f.has("debug/deps/a.rlib"));
  assert.equal(f.run(), "same");
});

test("빌드 중이면 지우지 않고 다음에 다시 시도한다", (t) => {
  const f = fixture(t, { last: { ...NOW, app: "0.8.0" } });
  assert.equal(f.run(true), "busy");
  assert.equal(f.calls(), 0);
  assert.equal(f.run(), "crates");
});

test("Cargo 폴더가 아니면 손대지 않는다", (t) => {
  const f = fixture(t, { tag: false, last: { ...NOW, rust: "1.0.0" } });
  assert.equal(f.run(), "none");
  assert.ok(f.has("debug/deps/a.rlib"));
});

test("지난번에 지우다 만 것을 마저 지운다", (t) => {
  const f = fixture(t, { last: NOW });
  f.write(".trash/run-1/0/old.rlib");
  assert.equal(f.run(), "same");
  assert.ok(!f.has(".trash"));
});

test("저장소에서 버전을 읽는다", () => {
  const { app, rust } = currentVersions();
  assert.match(app, /^\d+\.\d+\.\d+/);
  assert.match(rust, /^\d+\.\d+/);
});
