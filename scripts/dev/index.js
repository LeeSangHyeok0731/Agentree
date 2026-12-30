// 개발 실행: ./dev --website --tui --app --plugin-tui --plugin-light (여러 개를 함께 고를 수 있다)
const { spawn, spawnSync } = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const readline = require("node:readline");

const root = path.join(__dirname, "../..");
const windows = process.platform === "win32";

const USAGE = `사용법: ./dev [--website] [--app] [--tui | --plugin-tui | --plugin-light] [-- 인자]

  --website       다운로드 사이트 (http://localhost:3000/)
  --app           데스크톱 앱
  --tui           터미널 화면
  --plugin-tui    Claude Code 플러그인: TUI를 그대로 띄우는 버전
  --plugin-light  Claude Code 플러그인: 트리만 간단히 보여주는 버전

플러그인은 빌드한 뒤 Claude Code를 열어 주니 /agentree를 치면 됩니다.
-- 뒤의 인자는 TUI나 Claude Code로 넘깁니다.

예: ./dev --website --app
    ./dev --tui -- --all
    ./dev --plugin-light`;

/** 터미널 전체를 쓰므로 한 번에 하나만 띄운다 */
const FOREGROUND = ["tui", "plugin-tui", "plugin-light"];

// npm을 거치지 않고 node로 바로 띄운다. Windows에서 Ctrl+C 때 배치 파일이 되묻지 않게 하려는 것이다.
/** 빌드한 agentree의 복사본. Windows는 실행 중인 파일을 바꾸지 못해, 패널을 켜 둔 채로도 다시 빌드할 수 있게 한다. */
function copyBuilt() {
  const exe = windows ? "agentree.exe" : "agentree";
  const dir = path.join(root, "target/dev/plugin");
  fs.mkdirSync(dir, { recursive: true });
  for (const old of fs.readdirSync(dir)) {
    try {
      fs.rmSync(path.join(dir, old), { recursive: true });
    } catch {
      // 다른 Claude Code가 아직 쓰고 있다
    }
  }
  const copy = path.join(fs.mkdtempSync(path.join(dir, "run-")), exe);
  fs.copyFileSync(path.join(root, "target/debug", exe), copy);
  return copy;
}

const plugin = (dir) => ({
  cwd: ".",
  build: ["cargo", ["build", "-p", "agentree-tui"]],
  // 설치된 agentree 대신 방금 빌드한 것을 쓰게 한다
  env: () => ({ AGENTREE_BIN: copyBuilt() }),
  command: (args) => ["claude", ["--plugin-dir", path.join(root, dir), ...args]],
});

const TARGETS = {
  website: {
    install: "site",
    cwd: "site",
    command: () => [process.execPath, [path.join(root, "site/node_modules/next/dist/bin/next"), "dev", "-H", "127.0.0.1", "-p", "3000"]],
  },
  app: {
    install: "desktop-ui",
    cwd: "crates/desktop",
    command: () => [process.execPath, [path.join(root, "desktop-ui/node_modules/@tauri-apps/cli/tauri.js"), "dev"]],
  },
  tui: {
    cwd: ".",
    command: (args) => ["cargo", ["run", "-p", "agentree-tui", "--", ...args]],
  },
  "plugin-tui": plugin("plugin"),
  "plugin-light": plugin("plugin-light"),
};

function parseArgs(argv) {
  const split = argv.indexOf("--");
  const flags = split < 0 ? argv : argv.slice(0, split);
  const args = split < 0 ? [] : argv.slice(split + 1);
  const unknown = flags.find((f) => !f.startsWith("--") || !Object.hasOwn(TARGETS, f.slice(2)));
  if (unknown !== undefined) return { error: `모르는 옵션입니다: ${unknown}` };
  const targets = Object.keys(TARGETS).filter((t) => flags.includes(`--${t}`));
  if (!targets.length) return { error: "실행할 것을 하나 이상 고르세요." };
  const foreground = targets.filter((t) => FOREGROUND.includes(t));
  if (foreground.length > 1) return { error: `함께 띄울 수 없습니다: ${foreground.map((t) => `--${t}`).join(", ")}` };
  if (args.length && !foreground.length) return { error: "-- 뒤의 인자는 --tui나 플러그인과 함께 써야 합니다." };
  return { targets, args };
}

function install(dir) {
  if (fs.existsSync(path.join(root, dir, "node_modules"))) return;
  console.log(`${dir}: npm install (처음 한 번)`);
  const r = spawnSync("npm install", { cwd: path.join(root, dir), stdio: "inherit", shell: true });
  if (r.status !== 0) process.exit(r.status ?? 1);
}

function build([command, args]) {
  const r = spawnSync(command, args, { cwd: root, stdio: "inherit" });
  if (r.status !== 0) process.exit(r.status ?? 1);
}

function killTree(child) {
  if (child.exitCode !== null || child.signalCode !== null || !child.pid) return;
  if (windows) {
    spawnSync("taskkill", ["/pid", String(child.pid), "/T", "/F"], { stdio: "ignore" });
  } else {
    try {
      process.kill(-child.pid, "SIGTERM");
    } catch {
      // 이미 끝났다
    }
  }
}

function main() {
  const argv = process.argv.slice(2);
  if (argv.includes("--help") && !argv.slice(0, argv.indexOf("--help")).includes("--")) {
    console.log(USAGE);
    return;
  }
  const { targets, args: passed, error } = parseArgs(argv);
  if (error) {
    console.error(`${error}\n\n${USAGE}`);
    process.exitCode = 1;
    return;
  }
  for (const t of targets) if (TARGETS[t].install) install(TARGETS[t].install);
  for (const t of targets) if (TARGETS[t].build) build(TARGETS[t].build);

  // TUI와 Claude Code는 터미널 전체를 쓰므로, 함께 띄운 것의 출력은 파일로 보낸다
  const withTui = targets.some((t) => FOREGROUND.includes(t));
  const logDir = path.join(root, "target", "dev");
  if (withTui) fs.mkdirSync(logDir, { recursive: true });

  const background = [];
  const failures = [];
  let stopping = false;
  const stop = () => {
    if (stopping) return;
    stopping = true;
    background.forEach(killTree);
    failures.forEach((f) => console.error(f));
  };
  for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"]) {
    process.on(signal, () => {
      process.exitCode = 130;
      stop();
    });
  }

  for (const name of targets) {
    const target = TARGETS[name];
    const [command, args] = target.command(passed);
    const cwd = path.join(root, target.cwd);
    const foreground = FOREGROUND.includes(name);
    const log = withTui && !foreground ? path.join(logDir, `${name}.log`) : null;
    const prefixed = !withTui && targets.length > 1;

    let output = "inherit";
    if (log) output = fs.openSync(log, "w");
    else if (prefixed) output = "pipe";
    const child = spawn(command, args, {
      cwd,
      env: { ...process.env, ...target.env?.() },
      stdio: [foreground ? "inherit" : "ignore", output, output],
      // Unix에서는 프로세스 그룹째로 끝낼 수 있게 따로 묶는다
      detached: !windows && !foreground,
    });
    if (log) {
      fs.closeSync(output);
      console.log(`${name}: 로그는 ${path.relative(process.cwd(), log)}`);
    }
    if (prefixed) {
      for (const stream of [child.stdout, child.stderr]) {
        readline.createInterface({ input: stream }).on("line", (line) => console.log(`[${name}] ${line}`));
      }
    }
    if (!foreground) background.push(child);

    child.on("error", (e) => {
      console.error(`${name}: 실행하지 못했습니다: ${e.message}`);
      process.exitCode = 1;
      if (foreground) stop();
    });
    child.on("exit", (code) => {
      if (code && !stopping) {
        process.exitCode = code;
        const message = `${name}: 오류로 끝났습니다 (코드 ${code})${log ? `. 로그: ${log}` : ""}`;
        // TUI 화면을 깨지 않게 TUI가 끝난 뒤에 알린다
        if (log) failures.push(message);
        else console.error(message);
      }
      if (foreground) stop();
    });
  }
}

module.exports = { TARGETS, parseArgs };
if (require.main === module) main();
