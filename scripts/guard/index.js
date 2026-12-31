// Claude Code가 셸 명령을 실행하기 전에 확인한다(.claude/settings.json의 PreToolUse 훅).
//   deny → 막고, 대신 할 일을 Claude에게 알려 준다
//   ask  → 사용자에게 물어본다
// 실수를 막는 장치일 뿐 보안 경계는 아니다. 변수나 스크립트 파일 속에 숨은 명령은 보지 못한다.
const { execFileSync } = require("node:child_process");
const os = require("node:os");
const path = require("node:path");

const root = path.join(__dirname, "../..");

const deny = (reason) => ({ decision: "deny", reason });
const ask = (reason) => ({ decision: "ask", reason });

/**
 * 명령을 단어로 나눠 `;`, `&&`, `|`, 줄바꿈마다 끊는다. 따옴표와 heredoc 안의 글은 명령으로 보지 않아,
 * 커밋 메시지에 적은 명령에 걸리지 않는다.
 */
function parse(text, powershell = false) {
  const escape = powershell ? "`" : "\\";
  const commands = [];
  let words = [];
  let word = null;
  let heredocs = [];
  const endWord = () => {
    if (word !== null) words.push(word);
    word = null;
  };
  const endCommand = () => {
    endWord();
    if (words.length) commands.push(words);
    words = [];
  };
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    const rest = text.slice(i);
    let m;
    if (powershell && (m = /^@(['"])\r?\n([\s\S]*?)\r?\n\1@/.exec(rest))) {
      word = (word ?? "") + m[2];
      i += m[0].length;
    } else if (!powershell && (m = /^<<(-?)[ \t]*(["']?)([\w.]+)\2/.exec(rest)) && text[i - 1] !== "<") {
      heredocs.push({ tabs: m[1] === "-", end: m[3] });
      endWord();
      i += m[0].length;
    } else if (c === "\n") {
      endCommand();
      i++;
      for (const { tabs, end } of heredocs) {
        while (i < text.length) {
          const eol = text.indexOf("\n", i);
          const line = text.slice(i, eol < 0 ? text.length : eol).replace(/\r$/, "");
          i = eol < 0 ? text.length : eol + 1;
          if ((tabs ? line.replace(/^\t+/, "") : line) === end) break;
        }
      }
      heredocs = [];
    } else if (c === escape && i + 1 < text.length) {
      const next = /^\r?\n/.exec(text.slice(i + 1));
      if (next) i += 1 + next[0].length; // 다음 줄로 이어진다
      else {
        word = (word ?? "") + text[i + 1];
        i += 2;
      }
    } else if (c === "'" || c === '"') {
      word ??= "";
      i++;
      while (i < text.length && text[i] !== c) {
        if (c === '"' && text[i] === escape && i + 1 < text.length) i++;
        word += text[i++];
      }
      i++;
    } else if (c === "#" && word === null) {
      while (i < text.length && text[i] !== "\n") i++;
    } else if (c === "&" && (text[i - 1] === ">" || text[i + 1] === ">")) {
      word = (word ?? "") + c; // 2>&1, &>
      i++;
    } else if (/[;&|(){}]/.test(c)) {
      // {a,b}나 ${x}, @{u}처럼 단어에 붙은 중괄호는 나누지 않는다
      if (/[{}]/.test(c) && word !== null) word += c;
      else endCommand();
      i++;
    } else if (/\s/.test(c)) {
      endWord();
      i++;
    } else {
      word = (word ?? "") + c;
      i++;
    }
  }
  endCommand();
  return commands;
}

/** 앞에 붙은 환경 변수와 감싸는 명령을 떼고 이름을 소문자로 맞춘다. */
function unwrap(words) {
  let i = 0;
  while (i < words.length && (/^\w+=/.test(words[i]) || /^(sudo|env|command|exec|time|nohup|then|do|else|if|!)$/.test(words[i]))) i++;
  const [name = "", ...args] = words.slice(i);
  return { name: name.split(/[\\/]/).pop().toLowerCase().replace(/\.(exe|cmd)$/, ""), args };
}

/** Git Bash의 /c/... 경로와 ~를 Windows 경로로 바꿔 읽는다. */
function resolvePath(cwd, file) {
  let p = file.replace(/^(~|\$HOME|\$\{HOME\}|\$env:USERPROFILE)(?=$|[\\/])/i, () => os.homedir());
  if (process.platform === "win32") p = p.replace(/^\/([a-z])(?=$|\/)/i, "$1:/");
  return path.resolve(cwd, p);
}

/** `dir`이 이 저장소(워크트리 포함)면 현재 브랜치를, 아니면 null을 돌려준다. */
function currentBranch(dir) {
  const git = (cwd, ...args) =>
    execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], windowsHide: true }).trim();
  try {
    const common = (cwd) => path.resolve(cwd, git(cwd, "rev-parse", "--git-common-dir")).toLowerCase();
    return common(dir) === common(root) ? git(dir, "branch", "--show-current") : null;
  } catch {
    return null;
  }
}

const has = (args, ...flags) => args.some((a) => flags.includes(a));
/** `-fd`처럼 묶어 쓴 짧은 옵션에서 글자를 찾는다. */
const short = (args, letter) => args.some((a) => /^-[a-zA-Z]+$/.test(a) && a.includes(letter));

const USE_BRANCH = "main에서 직접 작업하지 않습니다. `git switch -c <종류>/<이름>`으로 브랜치를 만들어 PR로 올리세요.";

function checkPush(args, branch) {
  const plain = [];
  for (let i = 0; i < args.length; i++) {
    if (/^(-o|--push-option|--repo|--receive-pack|--exec)$/.test(args[i])) i++;
    else if (!args[i].startsWith("-") && !/^\d*[<>]/.test(args[i])) plain.push(args[i]);
  }
  const refs = plain.slice(1);
  const tagWord = refs.includes("tag");
  const targets = refs.map((ref) => {
    const to = ref.replace(/^\+/, "").split(":").pop().replace(/^refs\/heads\//, "");
    return /^(HEAD|@)$/.test(to) ? branch : to;
  });
  if (!refs.length && !has(args, "--tags")) targets.push(branch);

  if (has(args, "--all", "--branches", "--mirror")) return deny("모든 브랜치를 한꺼번에 push하지 않습니다. 올릴 브랜치만 적으세요.");
  if (targets.includes("main")) return deny(`main에 직접 push하지 않습니다. ${USE_BRANCH}`);
  if (has(args, "--force") || short(args, "f") || refs.some((r) => r.startsWith("+")))
    return deny("--force는 다른 곳에서 올린 커밋을 지울 수 있습니다. 꼭 필요하면 --force-with-lease를 쓰세요.");
  if (has(args, "--tags", "--follow-tags") || tagWord || targets.some((t) => t && /^(refs\/tags\/|v\d)/.test(t)))
    return ask("태그를 push하면 릴리스 빌드가 시작됩니다. 진행할까요?");
  return null;
}

function checkGit(args, context) {
  let i = 0;
  let dir = context.cwd;
  for (; i < args.length && args[i].startsWith("-"); i++) {
    if (args[i] === "-C") dir = resolvePath(dir, args[++i] ?? ".");
    else if (/^(-c|--git-dir|--work-tree|--namespace)$/.test(args[i])) i++;
  }
  const sub = args[i];
  const rest = args.slice(i + 1);
  // 앞 명령이 브랜치를 바꿨으면 그 브랜치로 본다
  const branch = () => context.switched ?? context.branchOf(dir);

  if (/^(commit|push|merge|rebase|cherry-pick|am)$/.test(sub) && (has(rest, "--no-verify") || (sub === "commit" && short(rest, "n"))))
    return deny("--no-verify로 확인을 건너뛰지 않습니다. 실패한 원인을 고치세요.");
  switch (sub) {
    case "commit":
    case "cherry-pick":
    case "revert":
      return branch() === "main" ? deny(USE_BRANCH) : null;
    case "push":
      return checkPush(rest, branch());
    case "switch":
    case "checkout": {
      if (has(rest, "--force", "--discard-changes") || short(rest, "f")) return ask("커밋하지 않은 변경이 사라집니다. 진행할까요?");
      if (sub === "checkout" && has(rest, "--", ".")) return ask("파일의 커밋하지 않은 변경이 사라집니다. 진행할까요?");
      const name = rest.find((a) => !a.startsWith("-"));
      if (name) context.switched = name;
      return null;
    }
    case "restore":
      return has(rest, "--staged", "-S") && !has(rest, "--worktree", "-W")
        ? null
        : ask("파일의 커밋하지 않은 변경이 사라집니다. 진행할까요?");
    case "reset":
      return has(rest, "--hard") ? ask("git reset --hard는 커밋하지 않은 변경을 지웁니다. 진행할까요?") : null;
    case "clean":
      return (short(rest, "f") || has(rest, "--force")) && !short(rest, "n") && !has(rest, "--dry-run")
        ? ask("git clean은 추적하지 않는 파일을 되돌릴 수 없게 지웁니다. 진행할까요?")
        : null;
    case "stash":
      return has(rest.slice(0, 1), "drop", "clear") ? ask("넣어 둔 변경이 사라집니다. 진행할까요?") : null;
    case "branch":
      return short(rest, "D") || (has(rest, "--delete") && has(rest, "--force"))
        ? ask("병합하지 않은 커밋이 있어도 브랜치를 지웁니다. 진행할까요?")
        : null;
    default:
      return null;
  }
}

function checkGh(args) {
  const [group, action] = args;
  if (group === "release" && /^(create|edit|delete|upload|delete-asset)$/.test(action ?? ""))
    return ask("Release를 공개하거나 바꾸면 사용자에게 바로 업데이트가 나갈 수 있습니다. 진행할까요?");
  if (group === "repo" && /^(delete|archive|rename|edit)$/.test(action ?? "")) return ask("GitHub 저장소 설정을 바꿉니다. 진행할까요?");
  if (group === "secret" && /^(set|delete|remove)$/.test(action ?? "")) return ask("GitHub Secrets를 바꿉니다. 진행할까요?");
  return null;
}

/** 저장소, 홈 폴더, 드라이브를 통째로 지우는 것만 막는다. target이나 node_modules는 지워도 된다. */
function checkRemove(name, args, cwd) {
  const recursive =
    name === "rm"
      ? short(args, "r") || short(args, "R") || has(args, "--recursive")
      : args.some((a) => /^-r(e(c(u(r(se?)?)?)?)?)?$/i.test(a) || /^\/s$/i.test(a));
  if (!recursive) return null;
  for (const arg of args) {
    if (/^-/.test(arg) || (name !== "rm" && /^\/[a-z]$/i.test(arg))) continue;
    const target = resolvePath(cwd, arg.replace(/(^|[\\/])\*$/, "$1") || ".");
    const inside = (child) => {
      const rel = path.relative(target, child);
      return !rel || (!rel.startsWith("..") && !path.isAbsolute(rel));
    };
    const rel = path.relative(root, target);
    if (inside(root) || inside(os.homedir()) || rel === ".git" || rel.startsWith(`.git${path.sep}`))
      return deny(`${arg}: 저장소나 홈 폴더를 통째로 지우는 명령입니다. 지울 폴더를 정확히 적으세요.`);
  }
  return null;
}

/** 명령 전체를 확인한다. 막을 것이 하나라도 있으면 deny가 ask보다 먼저다. */
function check(text, { powershell = false, cwd = root, branchOf = currentBranch } = {}, depth = 0) {
  const context = { cwd, branchOf, switched: undefined };
  let question = null;
  const commits = [];
  for (const words of parse(text, powershell)) {
    const { name, args } = unwrap(words);
    let result = null;
    if (/^(cd|pushd|set-location)$/.test(name)) {
      const dir = args.find((a) => !a.startsWith("-"));
      if (dir) context.cwd = resolvePath(context.cwd, dir);
      context.switched = undefined;
    } else if (name === "git") {
      result = checkGit(args, context);
      commits.push(args.includes("commit"));
    } else if (name === "gh") {
      result = checkGh(args);
      commits.push(args[0] === "pr" && /^(create|edit)$/.test(args[1] ?? ""));
    } else if (/^(rm|remove-item|ri|rmdir|rd|del)$/.test(name)) {
      result = checkRemove(name, args, context.cwd);
    } else if (/^(bash|sh|zsh|pwsh|powershell)$/.test(name) && depth < 3) {
      const at = args.findIndex((a) => /^-(\w*c|command)$/i.test(a));
      const inner = /^(pwsh|powershell)$/.test(name);
      if (at >= 0) {
        const script = inner ? args.slice(at + 1).join(" ") : (args[at + 1] ?? "");
        result = check(script, { powershell: inner, cwd: context.cwd, branchOf }, depth + 1);
      }
    }
    if (result?.decision === "deny") return result;
    question ??= result;
  }
  // heredoc으로 넘긴 메시지도 보려고 원문에서 찾는다
  if (commits.includes(true) && /co-authored-by:.*(claude|anthropic)|generated with \[?claude/i.test(text))
    return deny("커밋과 PR에 Claude 표시(Co-Authored-By 등)를 넣지 않습니다. 그 줄을 빼고 다시 실행하세요.");
  return question;
}

function main() {
  let input = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (chunk) => (input += chunk));
  process.stdin.on("end", () => {
    const { tool_name, tool_input, cwd } = JSON.parse(input);
    const result = check(tool_input?.command ?? "", { powershell: tool_name === "PowerShell", cwd: cwd || root });
    if (!result) return;
    console.log(
      JSON.stringify({
        hookSpecificOutput: {
          hookEventName: "PreToolUse",
          permissionDecision: result.decision,
          permissionDecisionReason: result.reason,
        },
      }),
    );
  });
}

module.exports = { check, parse };
if (require.main === module) main();
