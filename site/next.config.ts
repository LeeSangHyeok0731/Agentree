import type { NextConfig } from "next";
import createNextIntlPlugin from "next-intl/plugin";

// GitHub Pages 프로젝트 사이트(…github.io/Agentree)로 정적 배포한다.
const config: NextConfig = {
  output: "export",
  // 개발 서버는 http://localhost:3000/ 에서 바로 열리게 배포 빌드에만 붙인다
  basePath: process.env.NODE_ENV === "production" ? "/Agentree" : "",
  images: { unoptimized: true },
  trailingSlash: true,
  // next dev가 AGENTS.md를 만들지 않게 한다
  agentRules: false,
  // 언어마다 <html>이 달라 공통 레이아웃이 없으므로 404 페이지를 따로 둔다 (app/global-not-found.tsx)
  experimental: { agentUpgrade: false, globalNotFound: true },
};

export default createNextIntlPlugin("./i18n/request.ts")(config);
