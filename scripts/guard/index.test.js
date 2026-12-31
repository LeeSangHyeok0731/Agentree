const test = require("node:test");
const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const os = require("node:os");
const path = require("node:path");
const { check } = require("./index.js");

const root = path.join(__dirname, "../..");
const on = (branch, extra) => (command) =>
  check(command, { cwd: root, branchOf: () => branch, ...extra })?.decision ?? "ok";
const feature = on("feat/x");
const main = on("main");
const pwsh = on("feat/x", { powershell: true });

function all(run, expected, commands) {
  for (const command of commands) assert.equal(run(command), expected, command);
}

test("평소 쓰는 명령은 그대로 둔다", () => {
  all(feature, "ok", [
    "git status && git diff | head -5",
    "git commit -m 'feat: x'",
    "git commit -am x",
    "git push",
    "git push -u origin HEAD",
    "git push origin feat/x 2>&1 | tail -3",
    "git push --force-with-lease",
    "git restore --staged a.rs",
    "git clean -nd",
    "git branch -d old",
    "git checkout -b feat/y",
    "gh pr create --title x --body y",
    "gh release list",
    "rm -rf target node_modules desktop-ui/dist",
    "rm a.txt",
    "cargo test --workspace",
  ]);
  all(main, "ok", ["git pull", "git log", "git switch feat/x", "git tag v1.0.0"]);
});

test("main에 직접 커밋하거나 push하지 못한다", () => {
  all(main, "deny", [
    "git commit -m x",
    "git add . && git commit -m x",
    "git -c a.b=c commit -m x",
    "GIT_EDITOR=true git commit",
    "git revert HEAD",
    "git push",
    "git push origin HEAD",
    'bash -c "git commit -m x"',
  ]);
  all(feature, "deny", [
    "git push origin main",
    "git push origin HEAD:main",
    "git push origin HEAD:refs/heads/main",
    "git push origin :main",
    "git push --all",
    "git switch main && git commit -m x",
  ]);
});

test("같은 명령에서 브랜치를 만들고 커밋하면 통과한다", () => {
  all(main, "ok", ["git switch -c feat/x && git commit -m x && git push -u origin HEAD", "git checkout -b feat/x; git commit -m x"]);
});

test("다른 저장소의 main은 막지 않는다", () => {
  assert.equal(check("git commit -m x", { cwd: os.tmpdir() }), null);
  assert.equal(check(`git -C "${os.tmpdir().replaceAll("\\", "/")}" commit -m x`, { cwd: root }), null);
});

test("강제 push와 확인 건너뛰기를 막는다", () => {
  all(feature, "deny", [
    "git push --force",
    "git push -f origin feat/x",
    "git push origin +feat/x",
    "git commit --no-verify -m x",
    "git commit -nm x",
  ]);
});

test("되돌릴 수 없는 git 명령은 물어본다", () => {
  all(feature, "ask", [
    "git reset --hard HEAD~1",
    "git clean -fd",
    "git checkout -- a.rs",
    "git checkout .",
    "git restore a.rs",
    "git stash drop",
    "git branch -D old",
  ]);
});

test("릴리스로 이어지는 명령은 물어본다", () => {
  all(feature, "ask", [
    "git push origin v1.2.3",
    "git tag v1.2.3 && git push origin v1.2.3",
    "git push --tags",
    "git push origin tag v1.2.3",
    "gh release edit v1.2.3 --draft=false",
    "gh secret set X",
  ]);
  assert.equal(main("git tag v1.2.3 && git push origin v1.2.3"), "ask");
});

test("묻는 명령 뒤에 막을 명령이 있으면 막는다", () => {
  assert.equal(feature("git stash drop; git push --force"), "deny");
});

test("저장소와 홈, 드라이브를 통째로 지우지 못한다", () => {
  all(feature, "deny", ["rm -rf .", "rm -rf ./*", "rm -rf ..", "rm -fr ~", "rm -rf $HOME/", "rm -rf /", "rm -r .git", "cd crates && rm -rf .."]);
  all(pwsh, "deny", ["Remove-Item -Recurse -Force .", "Remove-Item .git -Recurse", "ri -r ~"]);
  all(pwsh, "ok", ["Remove-Item -Recurse -Force target", "Remove-Item a.txt"]);
});

test("Claude 표시가 든 커밋과 PR을 막는다", () => {
  const trailer = "Co-Authored-By: Claude <noreply@anthropic.com>";
  all(feature, "deny", [
    `git commit -m "feat: x\n\n${trailer}"`,
    `git commit -F - <<'MSG'\nfeat: x\n\n${trailer}\nMSG`,
    `gh pr create --title x --body "Generated with [Claude Code](https://claude.com)"`,
  ]);
  assert.equal(pwsh(`git commit -m @'\nfeat: x\n\n${trailer}\n'@`), "deny");
  assert.equal(feature("git log --grep 'Co-Authored-By: Claude'"), "ok");
});

test("메시지와 주석, heredoc 속의 글은 명령으로 보지 않는다", () => {
  all(feature, "ok", [
    'git commit -m "fix: git push --force 막기; rm -rf /"',
    "git commit -F - <<'MSG'\nfix: x\n\ngit push --force\nrm -rf /\nMSG",
    "cat > a.md <<EOF\ngit reset --hard\nEOF\necho ok",
    "echo hi # git push --force",
    "echo 'git push origin main'",
  ]);
  assert.equal(pwsh("git commit -m @'\nfix: x\n\ngit push --force\n'@"), "ok");
  assert.equal(feature("cat <<EOF\nx\nEOF\ngit push --force"), "deny");
});

test("훅으로 돌면 Claude Code가 읽는 형식으로 답한다", () => {
  const run = (command) =>
    execFileSync(process.execPath, [path.join(__dirname, "index.js")], {
      input: JSON.stringify({ tool_name: "Bash", tool_input: { command }, cwd: root }),
      encoding: "utf8",
    });
  assert.equal(run("ls"), "");
  const { hookSpecificOutput: out } = JSON.parse(run("git push --force origin feat/x"));
  assert.equal(out.hookEventName, "PreToolUse");
  assert.equal(out.permissionDecision, "deny");
  assert.match(out.permissionDecisionReason, /--force-with-lease/);
});
