// 버전이 바뀌면 target에 남은 이전 버전의 빌드 결과물을 지운다. Cargo는 스스로 지우지 않는다.
//   앱 버전이 바뀜  → 우리 크레이트의 결과물만 (의존성은 다시 쓴다)
//   Rust 버전이 바뀜 → 전부 (의존성도 다시 쓸 수 없다)
// Claude Code를 시작할 때 자동으로 돈다(.claude/settings.json). 직접 실행: node scripts/clean-target
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const root = path.join(__dirname, "../..");
const CRATES = ["agentree-core", "agentree-tui", "agentree-desktop"];
/** 마지막으로 정리했을 때의 버전. target과 함께 지워지도록 그 안에 둔다. */
const STAMP = ".agentree-versions.json";
const TRASH = ".trash";
// 전부 비울 때도 남기는 것: 설치 파일, ./dev의 로그
const KEEP = new Set(["CACHEDIR.TAG", "dev", STAMP, TRASH, path.join("release", "bundle")]);

function currentVersions() {
  const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
  return {
    app: JSON.parse(read("crates/desktop/tauri.conf.json")).version,
    rust: /^channel\s*=\s*"([^"]+)"/m.exec(read("rust-toolchain.toml"))[1],
  };
}

function readStamp(target) {
  try {
    return JSON.parse(fs.readFileSync(path.join(target, STAMP), "utf8"));
  } catch {
    return null;
  }
}

/** 빌드가 돌고 있는지. 확인하지 못하면 돌고 있다고 보고 건드리지 않는다. */
function building() {
  try {
    const names =
      process.platform === "win32"
        ? execFileSync("tasklist", ["/FO", "CSV", "/NH"], { encoding: "utf8", windowsHide: true })
        : execFileSync("ps", ["-A", "-o", "comm="], { encoding: "utf8" });
    return /(^|["/])(cargo|rustc)(\.exe)?("|$)/im.test(names);
  } catch {
    return true;
  }
}

/** 우리 크레이트의 결과물만 지운다. `cargo clean -p`는 프로필 하나만 지우므로 나눠 부른다. */
function cleanCrates(target) {
  // target/clippy는 따로 쓰는 target 폴더다
  for (const dir of [target, path.join(target, "clippy")]) {
    for (const [profile, out] of [["dev", "debug"], ["release", "release"]]) {
      if (!fs.existsSync(path.join(dir, out))) continue;
      const args = ["clean", "--offline", "--quiet", "--profile", profile, "--target-dir", dir];
      execFileSync("cargo", [...args, ...CRATES.flatMap((c) => ["-p", c])], {
        cwd: root,
        stdio: ["ignore", "ignore", "pipe"],
        windowsHide: true,
      });
    }
  }
}

/** KEEP만 남기고 비운다. 실행 중인 프로그램이 들어 있어 못 지운 것을 돌려준다. */
function cleanAll(target) {
  const list = (dir) => fs.readdirSync(path.join(target, dir)).map((name) => path.join(dir, name));
  const entries = list("")
    .flatMap((entry) => (entry === "release" ? list(entry) : [entry]))
    .filter((entry) => !KEEP.has(entry));
  // 먼저 한꺼번에 옮겨서, 지우는 도중에 시작한 빌드가 반쯤 지워진 결과물을 쓰지 않게 한다
  const trash = path.join(target, TRASH);
  fs.mkdirSync(trash, { recursive: true });
  const bin = fs.mkdtempSync(path.join(trash, "run-"));
  const failed = [];
  entries.forEach((entry, i) => {
    try {
      fs.renameSync(path.join(target, entry), path.join(bin, String(i)));
    } catch {
      failed.push(entry);
    }
  });
  fs.rmSync(trash, { recursive: true, force: true, maxRetries: 3 });
  return failed;
}

function clean(target, now, { busy = building, crates = cleanCrates } = {}) {
  // Cargo가 만든 폴더가 아니면 손대지 않는다
  if (!fs.existsSync(path.join(target, "CACHEDIR.TAG"))) return { status: "none" };
  const last = readStamp(target);
  const done = (result) => {
    fs.writeFileSync(path.join(target, STAMP), JSON.stringify(now));
    return result;
  };
  if (!last) return done({ status: "first" });
  const rust = last.rust !== now.rust;
  if (!rust && last.app === now.app) {
    fs.rmSync(path.join(target, TRASH), { recursive: true, force: true }); // 지난번에 지우다 만 것
    return { status: "same" };
  }
  if (busy()) return { status: "busy" }; // 버전을 적지 않아 다음에 다시 시도한다
  if (rust) return done({ status: "all", last, failed: cleanAll(target) });
  crates(target);
  return done({ status: "crates", last });
}

function main() {
  const now = currentVersions();
  let message;
  try {
    const { status, last, failed } = clean(path.join(root, "target"), now);
    if (status === "busy") message = "버전이 바뀌었지만 빌드 중이라 이전 빌드 결과물을 지우지 않았습니다.";
    if (status === "crates") message = `앱 ${last.app} → ${now.app}: 이전 버전의 빌드 결과물을 지웠습니다.`;
    if (status === "all") {
      message = `Rust ${last.rust} → ${now.rust}: target을 비웠습니다. 다음 빌드는 처음부터 합니다.`;
      if (failed.length) message += ` 사용 중이라 남긴 것: ${failed.join(", ")}`;
    }
  } catch (e) {
    message = `이전 빌드 결과물을 지우지 못했습니다: ${e.message}`;
  }
  // 훅으로 돌 때 Claude Code가 읽는 형식
  if (message) console.log(JSON.stringify({ systemMessage: message }));
}

module.exports = { clean, currentVersions };
if (require.main === module) main();
