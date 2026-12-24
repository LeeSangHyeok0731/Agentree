#!/bin/sh
# 두 아키텍처의 CLI를 하나로 묶는다. Tauri가 .app을 만들기 직전에 부른다.
set -eu
export MACOSX_DEPLOYMENT_TARGET=12.0
out=target/universal-apple-darwin/release
rustup target add aarch64-apple-darwin x86_64-apple-darwin
for arch in aarch64 x86_64; do
  cargo build --release --locked -p agentree-tui --target "$arch-apple-darwin"
done
mkdir -p "$out"
lipo -create -output "$out/agentree" \
  target/aarch64-apple-darwin/release/agentree \
  target/x86_64-apple-darwin/release/agentree
# .app을 서명하려면 안에 든 실행 파일이 먼저 서명돼 있어야 한다
codesign --force --sign - "$out/agentree"
