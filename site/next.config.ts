import type { NextConfig } from "next";

// GitHub Pages 프로젝트 사이트(…github.io/Agentree)로 정적 배포한다.
const config: NextConfig = {
  output: "export",
  // 개발 서버는 http://localhost:3000/ 에서 바로 열리게 배포 빌드에만 붙인다
  basePath: process.env.NODE_ENV === "production" ? "/Agentree" : "",
  images: { unoptimized: true },
  trailingSlash: true,
  // next dev가 AGENTS.md를 만들지 않게 한다
  agentRules: false,
  experimental: { agentUpgrade: false },
};

export default config;
