const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");
const { editionFor } = require("./index.js");

const at = (file) => editionFor(path.join(__dirname, "../..", file));

test("크레이트의 Rust 파일만 정리한다", () => {
  assert.match(at("crates/core/src/lib.rs"), /^\d{4}$/);
  assert.equal(at("crates/core/Cargo.toml"), null);
  assert.equal(at("crates/core/src/no-such-file.rs"), null);
  assert.equal(at("README.md"), null);
  assert.equal(at("../other/crates/a/src/lib.rs"), null);
});
