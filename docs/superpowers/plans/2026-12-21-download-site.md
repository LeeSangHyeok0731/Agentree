# 소개·다운로드 사이트 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `site/`에 Next.js 정적 사이트를 만들어 Agentree를 소개하고, 빌드할 때 읽은 최신 Release로 OS에 맞는 설치 파일을 바로 받게 한 뒤 GitHub Pages에 배포한다.

**Architecture:** 순수 함수(`site/lib/*`)가 자산 분류, OS 감지, 형식화, 데모 프레임을 맡고 Vitest로 테스트한다. `app/page.tsx`(서버 컴포넌트)가 빌드할 때 GitHub API를 한 번 읽어 클라이언트 컴포넌트(다운로드 버튼, 트리 데모)에 넘긴다. `output: 'export'`로 정적 파일을 만들고 Actions가 Pages에 올린다.

**Tech Stack:** Next.js 16 (App Router), React 19, TypeScript 5, Vitest 5, GitHub Actions(`actions/upload-pages-artifact@v3`, `actions/deploy-pages@v4`)

## Global Constraints

- 설계 문서: `docs/superpowers/specs/2026-12-21-download-site-design.md`
- 언어는 한국어만. 문장은 짧고 평이하게(README 말투).
- 주소 `https://leesanghyeok0731.github.io/Agentree/`, `basePath: "/Agentree"`, `output: "export"`, `images.unoptimized: true`.
- 저장소 `LeeSangHyeok0731/Agentree`. API를 읽지 못해도 빌드는 성공하고 버튼은 `https://github.com/LeeSangHyeok0731/Agentree/releases/latest`로 간다.
- 다운로드 목록에서 제외: `.sig`, `latest.json`, `agentree-*-x86_64-windows.exe`, `agentree-*-x86_64-linux`(확장자 없는 업데이트용 실행 파일).
- 색: 배경 `#1b1d21`, 글자 `#d7dae0`, 흐린 글자 `#8b9099`, 테두리 `#2d3036`(앱과 같음). 모델 색은 TUI와 같게 opus 자주(magenta), sonnet 청록(cyan), haiku 초록(green).
- 커밋은 작은 단위로, 메시지는 한국어 `type(scope): 내용`. 공동저자 줄을 넣지 않는다.
- 명령은 모두 `site/`에서 실행한다(`cd site`).

## File Structure

```
site/
├─ package.json, package-lock.json, tsconfig.json, next.config.ts, vitest.config.ts, .gitignore
├─ lib/
│  ├─ format.ts        크기·날짜·경과 시간 표시
│  ├─ platform.ts      UA로 OS 감지
│  ├─ release.ts       GitHub Release 읽기·분류, 파일별 안내 문구
│  └─ demo.ts          트리 데모 데이터와 단계별 행 계산
├─ test/               위 네 파일의 Vitest 테스트
├─ components/
│  ├─ DownloadButton.tsx  (client) OS에 맞는 주 버튼
│  ├─ TreeDemo.tsx        (client) 움직이는 트리 데모
│  └─ DownloadTable.tsx   다운로드 표
└─ app/
   ├─ layout.tsx, page.tsx, globals.css
   ├─ icon.png          (favicon, crates/desktop/icons/icon.png 복사)
   └─ logo.png          (본문 로고, 같은 파일 복사)
.github/workflows/site.yml   빌드 후 Pages 배포
.github/workflows/ci.yml     site job 추가
```

---

### Task 1: 사이트 뼈대와 형식화·OS 감지 함수

**Files:**
- Create: `site/package.json`, `site/tsconfig.json`, `site/next.config.ts`, `site/vitest.config.ts`, `site/.gitignore`
- Create: `site/lib/format.ts`, `site/lib/platform.ts`
- Test: `site/test/format.test.ts`, `site/test/platform.test.ts`

**Interfaces:**
- Produces: `formatBytes(n: number): string`, `formatDate(iso: string): string`, `formatElapsed(seconds: number): string`, `type Platform = "windows" | "linux" | "other"`, `detectPlatform(userAgent: string, platform?: string): Platform`

- [ ] **Step 1: 프로젝트 파일 만들기**

`site/package.json`:
```json
{
  "name": "agentree-site",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "next dev",
    "build": "next build",
    "test": "vitest run"
  }
}
```
그다음 `cd site && npm install next@16 react@19 react-dom@19 && npm install -D typescript @types/react @types/react-dom @types/node vitest@5`.

`site/tsconfig.json`:
```json
{
  "compilerOptions": {
    "target": "ES2022",
    "lib": ["dom", "dom.iterable", "esnext"],
    "allowJs": false,
    "skipLibCheck": true,
    "strict": true,
    "noEmit": true,
    "esModuleInterop": true,
    "module": "esnext",
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "isolatedModules": true,
    "jsx": "react-jsx",
    "incremental": true,
    "plugins": [{ "name": "next" }]
  },
  "include": ["next-env.d.ts", "**/*.ts", "**/*.tsx", ".next/types/**/*.ts"],
  "exclude": ["node_modules", "out"]
}
```
(`next build`가 tsconfig를 고치면 그대로 둔다.)

`site/next.config.ts`:
```ts
import type { NextConfig } from "next";

// GitHub Pages 프로젝트 사이트(…github.io/Agentree)로 정적 배포한다.
const config: NextConfig = {
  output: "export",
  basePath: "/Agentree",
  images: { unoptimized: true },
  trailingSlash: true,
};

export default config;
```

`site/vitest.config.ts`:
```ts
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: { include: ["test/**/*.test.ts"] },
});
```

`site/.gitignore`:
```
node_modules/
.next/
out/
next-env.d.ts
*.tsbuildinfo
```

- [ ] **Step 2: 실패하는 테스트 쓰기**

`site/test/format.test.ts`:
```ts
import { describe, expect, it } from "vitest";
import { formatBytes, formatDate, formatElapsed } from "../lib/format";

describe("formatBytes", () => {
  it("1 KB 미만은 바이트", () => expect(formatBytes(416)).toBe("416 B"));
  it("MB는 소수 한 자리", () => {
    expect(formatBytes(4503522)).toBe("4.3 MB");
    expect(formatBytes(2080391)).toBe("2.0 MB");
    expect(formatBytes(83470840)).toBe("79.6 MB");
  });
  it("100 이상은 정수", () => expect(formatBytes(150 * 1024 * 1024)).toBe("150 MB"));
});

describe("formatDate", () => {
  it("UTC 기준 한국어 날짜", () => expect(formatDate("2026-12-21T02:40:00Z")).toBe("2026년 12월 21일"));
});

describe("formatElapsed", () => {
  it("TUI와 같은 분·초 형식", () => {
    expect(formatElapsed(36)).toBe("0m 36s");
    expect(formatElapsed(722)).toBe("12m 02s");
  });
});
```

`site/test/platform.test.ts`:
```ts
import { describe, expect, it } from "vitest";
import { detectPlatform } from "../lib/platform";

const WIN = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
const LINUX = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15";
const ANDROID = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36";
const CROS = "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

describe("detectPlatform", () => {
  it("Windows", () => expect(detectPlatform(WIN, "Win32")).toBe("windows"));
  it("Linux 데스크톱", () => expect(detectPlatform(LINUX, "Linux x86_64")).toBe("linux"));
  it("macOS는 지원하지 않으므로 other", () => expect(detectPlatform(MAC, "MacIntel")).toBe("other"));
  it("Android와 ChromeOS는 Linux로 보지 않는다", () => {
    expect(detectPlatform(ANDROID, "Linux armv8l")).toBe("other");
    expect(detectPlatform(CROS)).toBe("other");
  });
  it("빈 값은 other", () => expect(detectPlatform("")).toBe("other"));
});
```

- [ ] **Step 3: 테스트가 실패하는지 확인**

Run: `cd site && npm test`
Expected: FAIL — `../lib/format`, `../lib/platform`을 찾지 못함

- [ ] **Step 4: 구현**

`site/lib/format.ts`:
```ts
/** 파일 크기. 1 KB 미만은 바이트, 그 위는 소수 한 자리(100 이상은 정수). */
export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 ? Math.round(v) : v.toFixed(1)} ${units[i]}`;
}

/** 릴리스 날짜. 빌드 환경의 시간대와 상관없이 같은 결과가 나오도록 UTC로 읽는다. */
export function formatDate(iso: string): string {
  const d = new Date(iso);
  return `${d.getUTCFullYear()}년 ${d.getUTCMonth() + 1}월 ${d.getUTCDate()}일`;
}

/** 경과 시간. TUI와 같은 "12m 02s" 형식. */
export function formatElapsed(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s`;
}
```

`site/lib/platform.ts`:
```ts
export type Platform = "windows" | "linux" | "other";

/**
 * 방문자 OS. 설치 파일이 있는 Windows와 Linux 데스크톱만 구분한다.
 * Android와 ChromeOS도 UA에 Linux가 들어가므로 먼저 걸러 낸다.
 */
export function detectPlatform(userAgent: string, platform = ""): Platform {
  const s = `${platform} ${userAgent}`.toLowerCase();
  if (/android|iphone|ipad|cros/.test(s)) return "other";
  if (/windows|win32|win64/.test(s)) return "windows";
  if (/linux|x11/.test(s)) return "linux";
  return "other";
}
```

- [ ] **Step 5: 테스트 통과 확인**

Run: `cd site && npm test`
Expected: PASS (2 files)

- [ ] **Step 6: 커밋**

```bash
git add site/package.json site/package-lock.json site/tsconfig.json site/next.config.ts site/vitest.config.ts site/.gitignore site/lib site/test
git commit -m "feat(site): Next.js 사이트 뼈대와 크기·날짜·OS 감지 함수"
```

---

### Task 2: 최신 Release 읽기와 분류

**Files:**
- Create: `site/lib/release.ts`
- Test: `site/test/release.test.ts`

**Interfaces:**
- Consumes: `Platform` from `site/lib/platform.ts`
- Produces:
  - `REPO`, `REPO_URL`, `RELEASES_URL` (string 상수)
  - `type AssetKind = "windows-setup" | "linux-deb" | "linux-appimage" | "cli-windows" | "cli-linux"`
  - `interface Download { kind: AssetKind; name: string; size: number; url: string }`
  - `interface LatestRelease { version: string; publishedAt: string | null; notesUrl: string; downloads: Download[] }`
  - `toLatestRelease(r: GithubRelease): LatestRelease`
  - `fetchLatestRelease(fetchImpl?: typeof fetch, token?: string): Promise<LatestRelease | null>`
  - `primaryDownload(release: LatestRelease | null, platform: Platform): Download | null`
  - `KIND_INFO: Record<AssetKind, { os: string; label: string; install: (name: string) => string }>`

- [ ] **Step 1: 실패하는 테스트 쓰기**

`site/test/release.test.ts`:
```ts
import { describe, expect, it, vi } from "vitest";
import { KIND_INFO, fetchLatestRelease, primaryDownload, toLatestRelease, type GithubRelease } from "../lib/release";

const asset = (name: string, size = 1) => ({ name, size, browser_download_url: `https://example.com/${name}` });

const RELEASE: GithubRelease = {
  tag_name: "v0.3.2",
  published_at: "2026-12-21T02:40:00Z",
  html_url: "https://github.com/LeeSangHyeok0731/Agentree/releases/tag/v0.3.2",
  assets: [
    asset("agentree-0.3.2-x86_64-linux"),
    asset("agentree-0.3.2-x86_64-linux.sig"),
    asset("agentree-0.3.2-x86_64-linux.tar.gz"),
    asset("agentree-0.3.2-x86_64-windows.exe"),
    asset("agentree-0.3.2-x86_64-windows.exe.sig"),
    asset("agentree-0.3.2-x86_64-windows.zip"),
    asset("Agentree_0.3.2_amd64.AppImage"),
    asset("Agentree_0.3.2_amd64.deb"),
    asset("Agentree_0.3.2_x64-setup.exe", 4503522),
    asset("latest.json"),
  ],
};

describe("toLatestRelease", () => {
  it("설치 파일과 CLI 압축만 정해진 순서로 고르고 업데이트용 파일은 뺀다", () => {
    const r = toLatestRelease(RELEASE);
    expect(r.version).toBe("0.3.2");
    expect(r.publishedAt).toBe("2026-12-21T02:40:00Z");
    expect(r.downloads.map((d) => d.name)).toEqual([
      "Agentree_0.3.2_x64-setup.exe",
      "Agentree_0.3.2_amd64.deb",
      "Agentree_0.3.2_amd64.AppImage",
      "agentree-0.3.2-x86_64-windows.zip",
      "agentree-0.3.2-x86_64-linux.tar.gz",
    ]);
    expect(r.downloads[0]).toEqual({
      kind: "windows-setup",
      name: "Agentree_0.3.2_x64-setup.exe",
      size: 4503522,
      url: "https://example.com/Agentree_0.3.2_x64-setup.exe",
    });
  });

  it("없는 종류는 건너뛴다", () => {
    const r = toLatestRelease({ ...RELEASE, assets: [asset("Agentree_0.3.2_amd64.deb")] });
    expect(r.downloads.map((d) => d.kind)).toEqual(["linux-deb"]);
  });
});

describe("primaryDownload", () => {
  const r = toLatestRelease(RELEASE);
  it("Windows는 설치 파일, Linux는 .deb", () => {
    expect(primaryDownload(r, "windows")?.kind).toBe("windows-setup");
    expect(primaryDownload(r, "linux")?.kind).toBe("linux-deb");
  });
  it("그 밖의 OS나 Release가 없으면 null", () => {
    expect(primaryDownload(r, "other")).toBeNull();
    expect(primaryDownload(null, "windows")).toBeNull();
  });
});

describe("fetchLatestRelease", () => {
  it("API 응답을 분류하고 토큰이 있으면 붙인다", async () => {
    const f = vi.fn(async () => new Response(JSON.stringify(RELEASE), { status: 200 }));
    const r = await fetchLatestRelease(f as unknown as typeof fetch, "tok");
    expect(r?.version).toBe("0.3.2");
    const [url, init] = f.mock.calls[0] as unknown as [string, RequestInit];
    expect(url).toBe("https://api.github.com/repos/LeeSangHyeok0731/Agentree/releases/latest");
    expect((init.headers as Record<string, string>).Authorization).toBe("Bearer tok");
  });

  it("실패하면 null (빌드는 계속된다)", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const notFound = vi.fn(async () => new Response("", { status: 404 }));
    expect(await fetchLatestRelease(notFound as unknown as typeof fetch, "")).toBeNull();
    const offline = vi.fn(async () => {
      throw new Error("offline");
    });
    expect(await fetchLatestRelease(offline as unknown as typeof fetch, "")).toBeNull();
    warn.mockRestore();
  });
});

describe("KIND_INFO", () => {
  it(".deb 설치 안내에 파일 이름이 들어간다", () => {
    expect(KIND_INFO["linux-deb"].install("Agentree_0.3.2_amd64.deb")).toContain("./Agentree_0.3.2_amd64.deb");
  });
});
```

- [ ] **Step 2: 테스트가 실패하는지 확인**

Run: `cd site && npm test`
Expected: FAIL — `../lib/release`를 찾지 못함

- [ ] **Step 3: 구현**

`site/lib/release.ts`:
```ts
import type { Platform } from "./platform";

export const REPO = "LeeSangHyeok0731/Agentree";
export const REPO_URL = `https://github.com/${REPO}`;
/** API를 읽지 못했을 때 모든 다운로드 버튼이 가는 곳 */
export const RELEASES_URL = `${REPO_URL}/releases/latest`;

export type AssetKind = "windows-setup" | "linux-deb" | "linux-appimage" | "cli-windows" | "cli-linux";

export interface GithubAsset {
  name: string;
  size: number;
  browser_download_url: string;
}

export interface GithubRelease {
  tag_name: string;
  published_at: string | null;
  html_url: string;
  assets: GithubAsset[];
}

export interface Download {
  kind: AssetKind;
  name: string;
  size: number;
  url: string;
}

export interface LatestRelease {
  version: string;
  publishedAt: string | null;
  notesUrl: string;
  downloads: Download[];
}

// 보여줄 파일과 그 순서. 서명(.sig), latest.json, 업데이트용 CLI 실행 파일은 어디에도 걸리지 않는다.
const PATTERNS: [AssetKind, RegExp][] = [
  ["windows-setup", /_x64-setup\.exe$/],
  ["linux-deb", /_amd64\.deb$/],
  ["linux-appimage", /_amd64\.AppImage$/],
  ["cli-windows", /^agentree-.*-x86_64-windows\.zip$/],
  ["cli-linux", /^agentree-.*-x86_64-linux\.tar\.gz$/],
];

export const KIND_INFO: Record<AssetKind, { os: string; label: string; install: (name: string) => string }> = {
  "windows-setup": {
    os: "Windows",
    label: "설치 파일",
    install: () => "실행하면 앱과 agentree 명령이 함께 설치됩니다.",
  },
  "linux-deb": {
    os: "Linux (Debian/Ubuntu)",
    label: ".deb 패키지",
    install: (name) => `sudo apt install ./${name}`,
  },
  "linux-appimage": {
    os: "Linux (그 밖의 배포판)",
    label: "AppImage (앱만)",
    install: (name) => `chmod +x ${name} 후 실행합니다.`,
  },
  "cli-windows": {
    os: "Windows",
    label: "CLI만 (zip)",
    install: () => "압축을 풀어 PATH에 있는 폴더에 넣습니다.",
  },
  "cli-linux": {
    os: "Linux",
    label: "CLI만 (tar.gz)",
    install: () => "압축을 풀어 PATH에 있는 폴더에 넣습니다.",
  },
};

export function toLatestRelease(r: GithubRelease): LatestRelease {
  const downloads: Download[] = [];
  for (const [kind, re] of PATTERNS) {
    const a = r.assets.find((x) => re.test(x.name));
    if (a) downloads.push({ kind, name: a.name, size: a.size, url: a.browser_download_url });
  }
  return {
    version: r.tag_name.replace(/^v/, ""),
    publishedAt: r.published_at,
    notesUrl: r.html_url,
    downloads,
  };
}

/** 빌드할 때 한 번 부른다. 실패해도 빌드는 계속하고, 그때 사이트는 Release 페이지로 안내한다. */
export async function fetchLatestRelease(
  fetchImpl: typeof fetch = fetch,
  token: string | undefined = process.env.GITHUB_TOKEN,
): Promise<LatestRelease | null> {
  try {
    const res = await fetchImpl(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: {
        Accept: "application/vnd.github+json",
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
      },
    });
    if (!res.ok) {
      console.warn(`최신 Release를 읽지 못했습니다: HTTP ${res.status}`);
      return null;
    }
    return toLatestRelease((await res.json()) as GithubRelease);
  } catch (e) {
    console.warn(`최신 Release를 읽지 못했습니다: ${String(e)}`);
    return null;
  }
}

/** 첫 화면의 주 버튼이 가리킬 파일. 설치 파일이 없는 OS면 null. */
export function primaryDownload(release: LatestRelease | null, platform: Platform): Download | null {
  if (!release) return null;
  const kind: AssetKind | null = platform === "windows" ? "windows-setup" : platform === "linux" ? "linux-deb" : null;
  return kind ? (release.downloads.find((d) => d.kind === kind) ?? null) : null;
}
```

- [ ] **Step 4: 테스트 통과 확인**

Run: `cd site && npm test`
Expected: PASS (3 files)

- [ ] **Step 5: 커밋**

```bash
git add site/lib/release.ts site/test/release.test.ts
git commit -m "feat(site): 최신 Release를 읽어 설치 파일을 분류"
```

---

### Task 3: 트리 데모

**Files:**
- Create: `site/lib/demo.ts`, `site/components/TreeDemo.tsx`
- Test: `site/test/demo.test.ts`

**Interfaces:**
- Consumes: `formatElapsed` from `site/lib/format.ts`
- Produces:
  - `type Model = "opus" | "sonnet" | "haiku"`
  - `interface DemoRow { id: string; prefix: string; model: Model; label: string; status: "running" | "done"; elapsed: string; fresh: boolean }`
  - `DEMO_STEPS: number`(한 바퀴 단계 수), `demoRows(step: number): DemoRow[]`
  - `TreeDemo` (React client component, props 없음)

- [ ] **Step 1: 실패하는 테스트 쓰기**

`site/test/demo.test.ts`:
```ts
import { describe, expect, it } from "vitest";
import { DEMO_STEPS, demoRows } from "../lib/demo";

const lines = (step: number) => demoRows(step).map((r) => `${r.prefix}${r.label}`);

describe("demoRows", () => {
  it("처음에는 세션만 있다", () => {
    expect(lines(0)).toEqual(["로그인 기능 추가"]);
  });

  it("서브에이전트가 생긴 순서대로 TUI와 같은 가지로 붙는다", () => {
    expect(lines(4)).toEqual([
      "로그인 기능 추가",
      "├─ Explore — 관련 파일 탐색",
      "└─ Plan — 작업 순서 설계",
      "   ├─ general-purpose — 초안 작성",
      "   └─ Explore — 예시 조사",
    ]);
  });

  it("방금 생긴 노드는 fresh, 끝난 노드는 done", () => {
    const r = demoRows(6);
    expect(r.find((x) => x.label.startsWith("Explore — 관련"))?.status).toBe("done");
    expect(r.find((x) => x.label.startsWith("Plan"))?.status).toBe("running");
    expect(demoRows(4).find((x) => x.label.startsWith("Explore — 예시"))?.fresh).toBe(true);
    expect(demoRows(5).some((x) => x.fresh)).toBe(false);
  });

  it("경과 시간은 끝나면 멈춘다", () => {
    const at = (step: number) => demoRows(step).find((x) => x.label.startsWith("Explore — 관련"))?.elapsed;
    expect(at(6)).toBe(at(10));
    expect(demoRows(4)[0].elapsed).toBe("0m 36s");
  });

  it("한 바퀴 안에서 모든 단계가 그려진다", () => {
    for (let s = 0; s < DEMO_STEPS; s++) expect(demoRows(s).length).toBeGreaterThan(0);
  });
});
```

- [ ] **Step 2: 테스트가 실패하는지 확인**

Run: `cd site && npm test`
Expected: FAIL — `../lib/demo`를 찾지 못함

- [ ] **Step 3: 구현**

`site/lib/demo.ts`:
```ts
import { formatElapsed } from "./format";

export type Model = "opus" | "sonnet" | "haiku";

interface DemoNode {
  id: string;
  parent: string | null;
  model: Model;
  label: string;
  /** 생기는 단계 */
  start: number;
  /** 끝나는 단계. 세션은 끝나지 않는다. */
  end: number | null;
}

export interface DemoRow {
  id: string;
  /** TUI와 같은 가지 그림 ("├─ ", "   └─ " 등) */
  prefix: string;
  model: Model;
  label: string;
  status: "running" | "done";
  elapsed: string;
  /** 이 단계에서 막 생겼다 (강조) */
  fresh: boolean;
}

// 가짜 데이터: 세션 하나가 서브에이전트를 띄우고, 그 안에서 다시 둘을 띄운다.
const NODES: DemoNode[] = [
  { id: "s", parent: null, model: "opus", label: "로그인 기능 추가", start: 0, end: null },
  { id: "a", parent: "s", model: "haiku", label: "Explore — 관련 파일 탐색", start: 1, end: 6 },
  { id: "b", parent: "s", model: "opus", label: "Plan — 작업 순서 설계", start: 2, end: 9 },
  { id: "c", parent: "b", model: "sonnet", label: "general-purpose — 초안 작성", start: 3, end: 8 },
  { id: "d", parent: "b", model: "sonnet", label: "Explore — 예시 조사", start: 4, end: 7 },
];

/** 한 바퀴의 단계 수. 마지막 두 단계는 모두 끝난 모습을 잠깐 보여준다. */
export const DEMO_STEPS = 12;
/** 한 단계가 데모 안에서 흐르는 시간(초) */
const STEP_SECONDS = 9;

export function demoRows(step: number): DemoRow[] {
  const visible = NODES.filter((n) => n.start <= step);
  const rows: DemoRow[] = [];
  const walk = (node: DemoNode, lastFlags: boolean[]) => {
    const prefix =
      lastFlags.length === 0
        ? ""
        : lastFlags
            .slice(0, -1)
            .map((last) => (last ? "   " : "│  "))
            .join("") + (lastFlags.at(-1) ? "└─ " : "├─ ");
    const done = node.end !== null && node.end <= step;
    const until = done ? (node.end as number) : step;
    rows.push({
      id: node.id,
      prefix,
      model: node.model,
      label: node.label,
      status: done ? "done" : "running",
      elapsed: formatElapsed((until - node.start) * STEP_SECONDS),
      fresh: node.start === step,
    });
    const children = visible.filter((c) => c.parent === node.id);
    children.forEach((c, i) => walk(c, [...lastFlags, i === children.length - 1]));
  };
  for (const root of visible.filter((n) => n.parent === null)) walk(root, []);
  return rows;
}
```

- [ ] **Step 4: 테스트 통과 확인**

Run: `cd site && npm test`
Expected: PASS (4 files)

- [ ] **Step 5: TreeDemo 컴포넌트**

`site/components/TreeDemo.tsx`:
```tsx
"use client";

import { useEffect, useState } from "react";
import { DEMO_STEPS, demoRows } from "../lib/demo";

const STEP_MS = 1400;
/** 움직임 줄이기 설정일 때 보여줄 단계 (모든 가지가 보이는 순간) */
const STILL_STEP = 5;

/** 실제 TUI처럼 생긴 트리. 서브에이전트가 생기고 끝나는 모습을 반복한다. */
export function TreeDemo() {
  const [step, setStep] = useState(STILL_STEP);

  useEffect(() => {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    setStep(0);
    const t = setInterval(() => setStep((s) => (s + 1) % DEMO_STEPS), STEP_MS);
    return () => clearInterval(t);
  }, []);

  return (
    <figure className="demo" aria-label="Agentree 터미널 화면 데모">
      <div className="demo-bar">
        <span>Agentree · ~/work/my-app</span>
        <span className="demo-tag">데모</span>
      </div>
      <div className="demo-body" role="presentation">
        {demoRows(step).map((r) => (
          <div key={r.id} className={`demo-row${r.fresh ? " fresh" : ""}`}>
            <span className="demo-tree">{r.prefix}</span>
            <span className={`demo-status ${r.status}`}>{r.status === "running" ? "●" : "✓"}</span>{" "}
            <span className={`model ${r.model}`}>[{r.model}]</span> <span className="demo-label">{r.label}</span>
            <span className="demo-time">{r.elapsed}</span>
          </div>
        ))}
      </div>
      <div className="demo-help">↑↓ 이동  ←→ 접기/펼치기  Enter 대화  a 전체/활성  v 보기  q 종료</div>
    </figure>
  );
}
```

- [ ] **Step 6: 커밋**

```bash
git add site/lib/demo.ts site/test/demo.test.ts site/components/TreeDemo.tsx
git commit -m "feat(site): 서브에이전트가 생기고 끝나는 트리 데모"
```

---

### Task 4: 페이지, 다운로드 버튼과 표, 스타일

**Files:**
- Create: `site/components/DownloadButton.tsx`, `site/components/DownloadTable.tsx`
- Create: `site/app/layout.tsx`, `site/app/page.tsx`, `site/app/globals.css`
- Create: `site/app/icon.png`, `site/app/logo.png` (둘 다 `crates/desktop/icons/icon.png` 복사)

**Interfaces:**
- Consumes: `LatestRelease`, `Download`, `KIND_INFO`, `RELEASES_URL`, `REPO_URL`, `fetchLatestRelease`, `primaryDownload` (release.ts), `detectPlatform`, `Platform` (platform.ts), `formatBytes`, `formatDate` (format.ts), `TreeDemo` (components/TreeDemo.tsx)
- Produces: 빌드 결과 `site/out/` (index.html 포함)

- [ ] **Step 1: 아이콘 복사**

```bash
cp crates/desktop/icons/icon.png site/app/icon.png
cp crates/desktop/icons/icon.png site/app/logo.png
```

- [ ] **Step 2: DownloadButton**

`site/components/DownloadButton.tsx`:
```tsx
"use client";

import { useEffect, useState } from "react";
import { formatBytes } from "../lib/format";
import { detectPlatform, type Platform } from "../lib/platform";
import { KIND_INFO, RELEASES_URL, primaryDownload, type LatestRelease } from "../lib/release";

/** 방문자 OS에 맞는 설치 파일 버튼. OS를 알기 전과 설치 파일이 없는 OS는 다운로드 표로 보낸다. */
export function DownloadButton({ release }: { release: LatestRelease | null }) {
  const [platform, setPlatform] = useState<Platform | null>(null);

  useEffect(() => {
    setPlatform(detectPlatform(navigator.userAgent, navigator.platform));
  }, []);

  const main = platform ? primaryDownload(release, platform) : null;
  const fallbackHref = release ? "#download" : RELEASES_URL;

  return (
    <div className="cta">
      {main ? (
        <a className="btn primary" href={main.url}>
          {KIND_INFO[main.kind].os.split(" ")[0]}용 다운로드
        </a>
      ) : (
        <a className="btn primary" href={fallbackHref}>
          다운로드
        </a>
      )}
      <a className="btn" href={fallbackHref}>
        {main ? "다른 OS와 모든 파일" : "모든 파일 보기"}
      </a>
      <p className="cta-meta">
        {main
          ? `v${release?.version} · ${formatBytes(main.size)} · ${main.name}`
          : platform === "other"
            ? "Windows와 Linux를 지원합니다. macOS는 아직 지원하지 않습니다."
            : release
              ? `v${release.version}`
              : "GitHub Releases에서 받을 수 있습니다."}
      </p>
    </div>
  );
}
```

- [ ] **Step 3: DownloadTable**

`site/components/DownloadTable.tsx`:
```tsx
import { formatBytes } from "../lib/format";
import { KIND_INFO, RELEASES_URL, type LatestRelease } from "../lib/release";

export function DownloadTable({ release }: { release: LatestRelease | null }) {
  if (!release || release.downloads.length === 0) {
    return (
      <p>
        파일 목록을 불러오지 못했습니다. <a href={RELEASES_URL}>GitHub Releases</a>에서 받아 주세요.
      </p>
    );
  }
  return (
    <div className="table-wrap">
      <table className="downloads">
        <thead>
          <tr>
            <th>OS</th>
            <th>종류</th>
            <th>파일</th>
            <th>크기</th>
            <th>설치 방법</th>
          </tr>
        </thead>
        <tbody>
          {release.downloads.map((d) => (
            <tr key={d.kind}>
              <td>{KIND_INFO[d.kind].os}</td>
              <td>{KIND_INFO[d.kind].label}</td>
              <td>
                <a href={d.url}>{d.name}</a>
              </td>
              <td className="num">{formatBytes(d.size)}</td>
              <td>
                <code>{KIND_INFO[d.kind].install(d.name)}</code>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
```

- [ ] **Step 4: layout**

`site/app/layout.tsx`:
```tsx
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
```

- [ ] **Step 5: page**

`site/app/page.tsx`:
```tsx
import Image from "next/image";
import { DownloadButton } from "../components/DownloadButton";
import { DownloadTable } from "../components/DownloadTable";
import { TreeDemo } from "../components/TreeDemo";
import { formatDate } from "../lib/format";
import { REPO_URL, RELEASES_URL, fetchLatestRelease } from "../lib/release";
import logo from "./logo.png";

const FEATURES = [
  {
    title: "실시간 트리",
    body: "세션, 서브에이전트, 그 안에서 다시 띄운 서브에이전트까지 생기고 끝나는 순간 바로 보입니다.",
  },
  {
    title: "정확한 실행 상태",
    body: "마지막 기록 시각이 아니라 Claude Code 프로세스가 실제로 살아 있는지로 실행 중을 판단합니다.",
  },
  {
    title: "세 가지 보기",
    body: "v 키로 트리, 타임라인(실행 구간 막대), 요약(세션 통계)을 오갑니다.",
  },
  {
    title: "대화와 활동",
    body: "노드마다 모델, 역할, 경과 시간, 쓴 도구·MCP·스킬·훅을 보고, Enter로 대화 내용을 엽니다.",
  },
];

const KEYS: [string, string][] = [
  ["↑ ↓", "이동"],
  ["← →", "접기 / 펼치기"],
  ["a", "실행 중인 것만 / 전체"],
  ["v", "트리 → 타임라인 → 요약"],
  ["Enter", "대화 보기"],
  ["c / u", "업데이트 확인 / 설치 (TUI)"],
  ["q", "종료"],
];

export default async function Home() {
  const release = await fetchLatestRelease();
  const notesUrl = release?.notesUrl ?? RELEASES_URL;

  return (
    <main>
      <header className="top">
        <a className="brand" href="#">
          <Image src={logo} alt="" width={28} height={28} />
          Agentree
        </a>
        <nav>
          <a href="#features">기능</a>
          <a href="#download">다운로드</a>
          <a href="#start">사용법</a>
          <a href={REPO_URL}>GitHub</a>
        </nav>
      </header>

      <section className="hero">
        <div className="hero-text">
          <h1>
            Claude Code의 서브에이전트를
            <br />
            실시간 트리로 봅니다
          </h1>
          <p className="lead">
            지금 몇 개가 돌고 있는지, 어떤 모델이 어떤 일을 맡았는지 한눈에 보입니다. 터미널 화면과 작은 데스크톱
            창, 두 가지로 쓸 수 있습니다.
          </p>
          <DownloadButton release={release} />
          {release?.publishedAt && (
            <p className="released">
              v{release.version} · {formatDate(release.publishedAt)} ·{" "}
              <a href={notesUrl}>릴리스 노트</a>
            </p>
          )}
        </div>
        <TreeDemo />
      </section>

      <section id="features" className="block">
        <h2>무엇을 보여주나요</h2>
        <div className="grid">
          {FEATURES.map((f) => (
            <div key={f.title} className="card">
              <h3>{f.title}</h3>
              <p>{f.body}</p>
            </div>
          ))}
        </div>
      </section>

      <section className="block">
        <h2>두 가지 화면</h2>
        <div className="grid two">
          <div className="card">
            <h3>터미널 (TUI)</h3>
            <p>Claude Code를 실행한 폴더에서 바로 띄웁니다. 터미널을 둘로 나눠 한쪽에 claude, 다른 쪽에 agentree를 두면 좋습니다.</p>
            <pre>
              <code>{`agentree           # 이 폴더의 실행 중인 세션
agentree --all     # 지난 세션까지 모두
agentree <폴더>     # 다른 폴더`}</code>
            </pre>
          </div>
          <div className="card">
            <h3>데스크톱 창</h3>
            <p>
              작은 창에 같은 트리를 띄웁니다. 📁 버튼이나 o 키로 폴더를 고르고, t 키로 항상 위에 둘 수 있습니다. 마지막 폴더는
              기억해 둡니다.
            </p>
          </div>
        </div>
      </section>

      <section id="download" className="block">
        <h2>다운로드</h2>
        <p>
          설치 파일 하나로 데스크톱 앱과 <code>agentree</code> 명령이 함께 설치됩니다. 앱과 TUI는 새 버전을 확인해 서명을
          검증한 뒤 업데이트합니다.
        </p>
        <DownloadTable release={release} />
      </section>

      <section id="start" className="block">
        <h2>빠른 시작</h2>
        <ol className="steps">
          <li>OS에 맞는 파일을 받아 설치합니다. Windows는 설치한 뒤 새로 연 터미널에서 agentree를 쓸 수 있습니다.</li>
          <li>Claude Code를 실행한 폴더로 이동합니다.</li>
          <li>
            <code>agentree</code>를 실행하거나 데스크톱 앱에서 그 폴더를 고릅니다.
          </li>
        </ol>
        <table className="keys">
          <tbody>
            {KEYS.map(([k, v]) => (
              <tr key={k}>
                <td>
                  <kbd>{k}</kbd>
                </td>
                <td>{v}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="block">
        <h2>안전하게 만들었습니다</h2>
        <ul className="plain">
          <li>Claude Code가 이 컴퓨터에 남기는 기록(~/.claude)을 읽기만 합니다. 아무것도 바꾸거나 외부로 보내지 않습니다.</li>
          <li>업데이트 파일은 서명을 확인한 뒤에만 설치합니다.</li>
          <li>Anthropic이 만든 공식 도구가 아닙니다.</li>
        </ul>
      </section>

      <footer className="foot">
        <a href={REPO_URL}>GitHub 저장소</a>
        <a href={notesUrl}>릴리스 노트</a>
      </footer>
    </main>
  );
}
```

- [ ] **Step 6: 스타일**

`site/app/globals.css`:
```css
:root {
  --bg: #1b1d21;
  --panel: #202328;
  --fg: #d7dae0;
  --dim: #8b9099;
  --border: #2d3036;
  --line: #4b4f56;
  --accent: #98c379;
  --opus: #c678dd;
  --sonnet: #56b6c2;
  --haiku: #98c379;
  --mono: ui-monospace, "Cascadia Mono", "D2Coding", Consolas, "Malgun Gothic", monospace;
}
* { box-sizing: border-box; }
html { scroll-behavior: smooth; }
@media (prefers-reduced-motion: reduce) { html { scroll-behavior: auto; } }
body {
  margin: 0;
  background: var(--bg);
  color: var(--fg);
  font: 16px/1.65 "Pretendard", "Apple SD Gothic Neo", "Malgun Gothic", system-ui, sans-serif;
  word-break: keep-all;
}
a { color: var(--fg); text-underline-offset: 3px; }
a:hover { color: #fff; }
code, pre, kbd { font-family: var(--mono); font-size: 0.88em; }
main { max-width: 1080px; margin: 0 auto; padding: 0 24px; }

.top { display: flex; justify-content: space-between; align-items: center; padding: 20px 0; }
.brand { display: flex; align-items: center; gap: 10px; font-weight: 700; text-decoration: none; }
.top nav { display: flex; gap: 20px; font-size: 14px; }
.top nav a { color: var(--dim); text-decoration: none; }
.top nav a:hover { color: var(--fg); }

.hero { display: grid; grid-template-columns: 1fr 1.1fr; gap: 48px; align-items: center; min-height: 78vh; padding: 32px 0 64px; }
.hero h1 { font-size: 40px; line-height: 1.3; margin: 0 0 20px; letter-spacing: -0.02em; }
.lead { color: var(--dim); font-size: 17px; margin: 0 0 28px; max-width: 34em; }
.released { color: var(--dim); font-size: 13px; margin-top: 16px; }

.cta { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; }
.btn { display: inline-block; padding: 12px 20px; border: 1px solid var(--line); border-radius: 8px; text-decoration: none; font-weight: 600; font-size: 15px; }
.btn.primary { background: var(--fg); color: var(--bg); border-color: var(--fg); }
.btn.primary:hover { background: #fff; color: var(--bg); }
.btn:focus-visible, a:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
.cta-meta { flex-basis: 100%; color: var(--dim); font-size: 13px; margin: 4px 0 0; font-family: var(--mono); }

.demo { margin: 0; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; font-family: var(--mono); font-size: 13px; overflow: hidden; }
.demo-bar { display: flex; justify-content: space-between; padding: 8px 14px; border-bottom: 1px solid var(--border); font-weight: 700; }
.demo-tag { color: var(--dim); font-weight: 400; }
.demo-body { padding: 12px 14px; min-height: 168px; }
.demo-row { display: flex; white-space: pre; line-height: 1.75; border-radius: 4px; transition: background-color 0.6s; }
.demo-row.fresh { background: rgba(152, 195, 121, 0.14); }
.demo-tree { color: var(--line); }
.demo-status.running { color: var(--accent); }
.demo-status.done { color: var(--dim); }
.demo-label { overflow: hidden; text-overflow: ellipsis; }
.demo-time { margin-left: auto; padding-left: 16px; color: var(--dim); }
.demo-help { padding: 6px 14px; border-top: 1px solid var(--border); color: var(--dim); font-size: 12px; white-space: pre; overflow: hidden; }
.model.opus { color: var(--opus); }
.model.sonnet { color: var(--sonnet); }
.model.haiku { color: var(--haiku); }
@media (prefers-reduced-motion: reduce) { .demo-row { transition: none; } }

.block { padding: 72px 0; border-top: 1px solid var(--border); }
.block h2 { font-size: 26px; margin: 0 0 24px; letter-spacing: -0.01em; }
.block > p { color: var(--dim); max-width: 44em; }
.grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; }
.grid.two { grid-template-columns: 1fr 1fr; }
.card { padding: 20px; border: 1px solid var(--border); border-radius: 10px; background: var(--panel); }
.card h3 { margin: 0 0 8px; font-size: 17px; }
.card p { margin: 0; color: var(--dim); font-size: 15px; }
.card pre { margin: 16px 0 0; padding: 12px; background: var(--bg); border-radius: 6px; overflow-x: auto; }

.table-wrap { overflow-x: auto; }
table { border-collapse: collapse; width: 100%; font-size: 14px; }
th, td { text-align: left; padding: 10px 12px; border-bottom: 1px solid var(--border); vertical-align: top; }
th { color: var(--dim); font-weight: 600; }
td.num { font-family: var(--mono); white-space: nowrap; }
.downloads td a { font-family: var(--mono); font-size: 13px; }

.steps { padding-left: 1.2em; max-width: 44em; }
.steps li { margin-bottom: 8px; }
.keys { width: auto; margin-top: 24px; }
.keys td:first-child { width: 96px; }
kbd { padding: 2px 8px; border: 1px solid var(--line); border-radius: 4px; background: var(--panel); }
.plain { padding-left: 1.2em; max-width: 44em; }
.plain li { margin-bottom: 8px; }

.foot { display: flex; gap: 20px; padding: 32px 0 48px; border-top: 1px solid var(--border); font-size: 14px; color: var(--dim); }

@media (max-width: 880px) {
  .hero { grid-template-columns: 1fr; min-height: 0; }
  .hero h1 { font-size: 30px; }
  .grid, .grid.two { grid-template-columns: 1fr; }
  .top nav a:not(:last-child) { display: none; }
}
```

- [ ] **Step 7: 빌드 확인**

Run: `cd site && npm test && npm run build`
Expected: 테스트 PASS, 빌드 성공, `site/out/index.html` 생성. 출력 HTML에 `/Agentree/_next/`와 현재 버전(예: `0.3.2`)이 들어 있는지 확인:
```bash
grep -o '/Agentree/_next/[^"]*' site/out/index.html | head -2
grep -c '0.3.2' site/out/index.html
```

- [ ] **Step 8: 커밋**

```bash
git add site/app site/components/DownloadButton.tsx site/components/DownloadTable.tsx
git commit -m "feat(site): 소개 페이지와 OS별 다운로드 버튼·표"
```

---

### Task 5: Pages 배포와 CI

**Files:**
- Create: `.github/workflows/site.yml`
- Modify: `.github/workflows/ci.yml` (jobs 끝에 `site` job 추가)
- Modify: `README.md` (첫 문단 아래에 사이트 링크 한 줄)

- [ ] **Step 1: 배포 워크플로**

`.github/workflows/site.yml`:
```yaml
name: Site

# 소개·다운로드 사이트를 빌드해 GitHub Pages에 올린다.
# 빌드할 때 최신 Release를 읽으므로, Release를 공개하면 다시 배포해 링크를 최신으로 맞춘다.
on:
  push:
    branches: [main]
    paths: ["site/**", ".github/workflows/site.yml"]
  release:
    types: [published]
  workflow_dispatch:

permissions:
  contents: read
  pages: write
  id-token: write

concurrency:
  group: pages
  cancel-in-progress: false

jobs:
  build:
    runs-on: ubuntu-22.04
    timeout-minutes: 15
    defaults:
      run:
        working-directory: site
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
          cache-dependency-path: site/package-lock.json
      - run: npm ci
      - run: npm test
      - name: 빌드 (최신 Release 읽기)
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: npm run build
      - uses: actions/upload-pages-artifact@v3
        with:
          path: site/out

  deploy:
    needs: build
    runs-on: ubuntu-22.04
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@v4
```

- [ ] **Step 2: CI에 site job 추가**

`.github/workflows/ci.yml`의 `jobs:` 아래(기존 `test` job 뒤)에 추가:
```yaml
  site:
    name: site
    runs-on: ubuntu-22.04
    timeout-minutes: 15
    defaults:
      run:
        working-directory: site
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
          cache-dependency-path: site/package-lock.json
      - run: npm ci
      - run: npm test
      - name: 빌드
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
        run: npm run build
```

- [ ] **Step 3: README 링크**

`README.md` 첫 문단("…두 가지 방식으로 쓸 수 있습니다.") 바로 다음 줄에 빈 줄을 두고 추가:
```markdown
소개와 다운로드: https://leesanghyeok0731.github.io/Agentree/
```

- [ ] **Step 4: 워크플로 문법 확인**

Run: `python -I -c "import yaml,sys; [yaml.safe_load(open(f, encoding='utf-8')) for f in sys.argv[1:]]; print('ok')" .github/workflows/site.yml .github/workflows/ci.yml`
Expected: `ok` (PyYAML이 없으면 `npx --yes yaml-lint`로 대신 확인)

- [ ] **Step 5: 커밋**

```bash
git add .github/workflows/site.yml .github/workflows/ci.yml README.md
git commit -m "ci: 사이트를 GitHub Pages에 배포하고 CI에서 빌드"
```

- [ ] **Step 6: Pages 켜고 배포 (컨트롤러가 직접)**

```bash
gh api -X POST repos/LeeSangHyeok0731/Agentree/pages -f build_type=workflow
git push origin main
gh run list --workflow site.yml --limit 1
```
배포가 끝나면 `https://leesanghyeok0731.github.io/Agentree/`가 200을 주고, 본문에 최신 버전이 들어 있는지 확인한다.
