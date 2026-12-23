// target 폴더가 LIMIT을 넘으면 빌드 결과물을 비운다. Cargo는 오래된 결과물을 스스로 지우지 않는다.
// Claude Code를 시작할 때 자동으로 돈다(.claude/settings.json). 직접 실행: node scripts/clean-target
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");

const GB = 1024 ** 3;
const LIMIT = 10 * GB;
const TRASH = ".trash";

// 다시 만들기 번거롭거나 실행 중에 쓰는 것은 남긴다: 설치 파일, ./dev의 로그
const KEEP = new Set(["CACHEDIR.TAG", "dev", TRASH, path.join("release", "bundle")]);

/** 지울 수 있는 항목들(target 기준 경로). release는 bundle을 남기려고 한 단계 더 들어간다. */
function candidates(target) {
  const list = (dir) => fs.readdirSync(path.join(target, dir)).map((name) => path.join(dir, name));
  return list("")
    .flatMap((entry) => (entry === "release" ? list(entry) : [entry]))
    .filter((entry) => !KEEP.has(entry));
}

/** 항목들의 크기. `limit`을 넘으면 더 세지 않는다. Cargo가 하드 링크로 묶은 파일은 한 번만 센다. */
function measure(target, entries, limit) {
  const seen = new Set();
  const stack = entries.map((entry) => path.join(target, entry));
  let total = 0;
  while (stack.length && total <= limit) {
    const file = stack.pop();
    let stat;
    try {
      stat = fs.lstatSync(file, { bigint: true });
      if (stat.isDirectory()) {
        stack.push(...fs.readdirSync(file).map((name) => path.join(file, name)));
        continue;
      }
    } catch {
      continue; // 세는 사이에 지워졌다
    }
    if (stat.nlink > 1n) {
      if (seen.has(stat.ino)) continue;
      seen.add(stat.ino);
    }
    total += Number(stat.size);
  }
  return total;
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

/** 넘쳤으면 비우고 결과를 알려 준다. */
function clean(target, { limit = LIMIT, busy = building } = {}) {
  // Cargo가 만든 폴더가 아니면 손대지 않는다
  if (!fs.existsSync(path.join(target, "CACHEDIR.TAG"))) return { status: "none" };
  const trash = path.join(target, TRASH);
  const entries = candidates(target);
  if (measure(target, entries, limit) <= limit) {
    fs.rmSync(trash, { recursive: true, force: true }); // 지난번에 지우다 만 것
    return { status: "ok" };
  }
  if (busy()) return { status: "busy" };

  // 먼저 한꺼번에 옮겨서, 지우는 도중에 시작한 빌드가 반쯤 지워진 결과물을 쓰지 않게 한다
  fs.mkdirSync(trash, { recursive: true });
  const bin = fs.mkdtempSync(path.join(trash, "run-"));
  const failed = [];
  entries.forEach((entry, i) => {
    try {
      fs.renameSync(path.join(target, entry), path.join(bin, String(i)));
    } catch {
      failed.push(entry); // 실행 중인 프로그램이 들어 있다
    }
  });
  fs.rmSync(trash, { recursive: true, force: true, maxRetries: 3 });
  return { status: "cleaned", failed };
}

function main() {
  const { status, failed } = clean(path.join(__dirname, "../../target"));
  const limit = `${LIMIT / GB}GB`;
  let message;
  if (status === "busy") message = `target이 ${limit}를 넘었지만 빌드 중이라 비우지 않았습니다.`;
  if (status === "cleaned") {
    message = `target이 ${limit}를 넘어 비웠습니다. 다음 빌드는 처음부터 합니다.`;
    if (failed.length) message += ` 사용 중이라 남긴 것: ${failed.join(", ")}`;
  }
  // 훅으로 돌 때 Claude Code가 읽는 형식
  if (message) console.log(JSON.stringify({ systemMessage: message }));
}

module.exports = { clean, measure };
if (require.main === module) main();
