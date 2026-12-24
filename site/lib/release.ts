import type { Platform } from "./platform";

export const REPO = "LeeSangHyeok0731/Agentree";
export const REPO_URL = `https://github.com/${REPO}`;
/** API를 읽지 못했을 때 모든 다운로드 버튼이 가는 곳 */
export const RELEASES_URL = `${REPO_URL}/releases/latest`;

export type AssetKind =
  | "windows-setup"
  | "linux-deb"
  | "linux-appimage"
  | "macos-dmg"
  | "cli-windows"
  | "cli-linux"
  | "cli-macos";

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
  ["macos-dmg", /_universal\.dmg$/],
  ["cli-windows", /^agentree-.*-x86_64-windows\.zip$/],
  ["cli-linux", /^agentree-.*-x86_64-linux\.tar\.gz$/],
  ["cli-macos", /^agentree-.*-universal-macos\.tar\.gz$/],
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
  "macos-dmg": {
    os: "macOS 12.3 이상 (실험적)",
    label: ".dmg",
    install: () => "열어서 Agentree를 Applications로 끌어 넣습니다.",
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
  "cli-macos": {
    os: "macOS",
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
      signal: AbortSignal.timeout(15000),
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

const PRIMARY: Partial<Record<Platform, AssetKind>> = {
  windows: "windows-setup",
  linux: "linux-deb",
  macos: "macos-dmg",
};

/** 첫 화면의 주 버튼이 가리킬 파일. 설치 파일이 없는 OS면 null. */
export function primaryDownload(release: LatestRelease | null, platform: Platform): Download | null {
  if (!release) return null;
  return release.downloads.find((d) => d.kind === PRIMARY[platform]) ?? null;
}

/** 다운로드 카드에 들어갈 파일. 없는 파일은 null. */
export interface CardFiles {
  windows: Download | null;
  deb: Download | null;
  appImage: Download | null;
  mac: Download | null;
  cli: Download[];
}

export function cardFiles(release: LatestRelease | null): CardFiles {
  const pick = (kind: AssetKind) => release?.downloads.find((d) => d.kind === kind) ?? null;
  return {
    windows: pick("windows-setup"),
    deb: pick("linux-deb"),
    appImage: pick("linux-appimage"),
    mac: pick("macos-dmg"),
    cli: release?.downloads.filter((d) => d.kind.startsWith("cli-")) ?? [],
  };
}
