// Claude Code가 고친 .rs 파일을 rustfmt로 정리한다(.claude/settings.json의 PostToolUse 훅). CI는 cargo fmt --check로 확인한다.
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "../..");

/** 정리할 파일이면 그 크레이트의 edition을, 아니면 null을 돌려준다. */
function editionFor(file) {
  const rel = path.relative(root, file);
  if (!/^crates[\\/].+\.rs$/.test(rel) || !fs.existsSync(file)) return null;
  const manifest = path.join(root, "crates", rel.split(path.sep)[1], "Cargo.toml");
  return /^edition\s*=\s*"(\d+)"/m.exec(fs.readFileSync(manifest, "utf8"))?.[1] ?? null;
}

function main() {
  const { tool_input, cwd } = JSON.parse(fs.readFileSync(0, "utf8"));
  const file = path.resolve(cwd || root, tool_input?.file_path ?? "");
  const edition = editionFor(file);
  if (!edition) return;
  try {
    // 저장소의 rust-toolchain.toml을 쓰도록 루트에서 돌린다
    execFileSync("rustfmt", ["--edition", edition, file], { cwd: root, stdio: ["ignore", "ignore", "pipe"], windowsHide: true });
  } catch (e) {
    // 고치는 도중이라 문법이 깨졌을 수 있다. 막지 않고 알려만 준다.
    const additionalContext = `rustfmt가 ${path.relative(root, file)}을 정리하지 못했습니다:\n${String(e.stderr || e.message).slice(0, 1500)}`;
    console.log(JSON.stringify({ hookSpecificOutput: { hookEventName: "PostToolUse", additionalContext } }));
  }
}

module.exports = { editionFor };
if (require.main === module) main();
