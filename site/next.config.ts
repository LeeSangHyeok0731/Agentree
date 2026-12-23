import type { NextConfig } from "next";

// GitHub Pages 프로젝트 사이트(…github.io/Agentree)로 정적 배포한다.
const config: NextConfig = {
  output: "export",
  basePath: "/Agentree",
  images: { unoptimized: true },
  trailingSlash: true,
  // next dev가 AGENTS.md를 만들지 않게 한다
  agentRules: false,
  experimental: { agentUpgrade: false },
};

export default config;
