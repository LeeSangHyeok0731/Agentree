import type { NextConfig } from "next";

// GitHub Pages 프로젝트 사이트(…github.io/Agentree)로 정적 배포한다.
const config: NextConfig = {
  output: "export",
  basePath: "/Agentree",
  images: { unoptimized: true },
  trailingSlash: true,
};

export default config;
