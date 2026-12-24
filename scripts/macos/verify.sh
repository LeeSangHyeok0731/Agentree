#!/bin/bash
# 만든 .dmg를 열어 서명, 아키텍처, CLI, 앱 실행을 확인한다. CI 전용: ~/.claude에 시험용 기록을 쓴다.
set -euo pipefail
[ "${CI:-}" = true ] || { echo "CI에서만 돌립니다" >&2; exit 1; }
dmg=$1 version=$2 shot=$3

work=$(mktemp -d)
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$work/mnt"
ls -la "$work/mnt"
test -L "$work/mnt/Applications"
ditto "$work/mnt/Agentree.app" /Applications/Agentree.app
hdiutil detach "$work/mnt"

app=/Applications/Agentree.app
cli=$app/Contents/MacOS/agentree
codesign --verify --deep --strict --verbose=2 "$app"
for bin in "$cli" "$app/Contents/MacOS/agentree-desktop"; do
  lipo "$bin" -verify_arch arm64 x86_64
done
test "$(plutil -extract LSMinimumSystemVersion raw "$app/Contents/Info.plist")" = 12.3

# 업데이트할 때 받는 파일도 풀어서 확인한다
dist=$(dirname "$dmg")
mkdir "$work/update"
tar -xzf "$dist/Agentree_${version}_universal.app.tar.gz" -C "$work/update"
codesign --verify --deep --strict "$work/update/Agentree.app"
tar -xzf "$dist/agentree-$version-universal-macos.tar.gz" -C "$work/update"
test "$("$work/update/agentree" --version)" = "agentree $version"
cmp "$work/update/agentree" "$dist/agentree-$version-universal-macos"

# README가 안내하는 대로 링크로 실행한다
sudo mkdir -p /usr/local/bin
sudo ln -sf "$cli" /usr/local/bin/agentree
test "$(/usr/local/bin/agentree --version)" = "agentree $version"
if arch -x86_64 /usr/bin/true 2>/dev/null; then
  test "$(arch -x86_64 "$cli" --version)" = "agentree $version"
else
  echo "::warning::Rosetta가 없어 Intel 실행은 확인하지 못했습니다"
fi

# 시험용 기록: 이 스크립트의 pid로 살아 있는 세션처럼 보이게 한다
project="$work/한글 프로젝트"
mkdir -p "$project" "$HOME/.claude/projects/smoke" "$HOME/.claude/sessions"
real=$(cd "$project" && pwd -P)
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
cat > "$HOME/.claude/projects/smoke/smoke.jsonl" <<JSON
{"type":"user","cwd":"$real","timestamp":"$now","message":{"role":"user","content":"smoke"}}
{"type":"ai-title","aiTitle":"macOS smoke"}
{"type":"assistant","cwd":"$real","timestamp":"$now","message":{"id":"m1","model":"claude-opus-5-5","role":"assistant","content":[{"type":"text","text":"ok"}],"usage":{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}
JSON
echo "{\"pid\":$$,\"sessionId\":\"smoke\",\"cwd\":\"$real\",\"status\":\"busy\"}" > "$HOME/.claude/sessions/$$.json"
/usr/local/bin/agentree "$project" --dump | tee "$work/dump.txt"
# ●는 pid가 살아 있다고 판단했을 때만 나온다
grep -q "● .*macOS smoke" "$work/dump.txt"

open --env AGENTREE_DIR="$project" --env AGENTREE_NO_UPDATE=1 "$app"
sleep 10
screencapture -x "$shot" || echo "::warning::화면을 찍지 못했습니다"
pgrep -x agentree-desktop
pkill -x agentree-desktop
