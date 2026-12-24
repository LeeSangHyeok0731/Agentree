import { defineConfig } from "vite";

export default defineConfig({
  clearScreen: false,
  // macOS 12.3의 WebKit(Safari 15.4)까지 돌아야 한다. tauri.macos.conf.json의 최소 버전과 맞춘다
  build: { target: ["edge111", "safari15.4"] },
  server: { port: 5173, strictPort: true },
});
