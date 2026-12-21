import type { Metadata } from "next";
import "./globals.css";

export const metadata: Metadata = {
  title: "Agentree · Claude Code 서브에이전트를 실시간 트리로",
  description:
    "Claude Code 세션과 서브에이전트를 실시간 트리로 보여주는 도구. 터미널 화면과 작은 데스크톱 창을 Windows와 Linux에서 쓸 수 있습니다.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="ko">
      <body>{children}</body>
    </html>
  );
}
