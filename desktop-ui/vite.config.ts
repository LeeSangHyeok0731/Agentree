import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  // macOS 12.3의 WebKit(Safari 15.4)까지 돌아야 한다. tauri.macos.conf.json의 최소 버전과 맞춘다
  build: { target: ["edge111", "safari15.4"] },
  // 번역은 저장소 루트의 locales를 core와 함께 쓴다. 이 폴더 밖에서는 그것만 읽게 한다
  server: { port: 5173, strictPort: true, fs: { allow: [".", "../locales"] } },
});
