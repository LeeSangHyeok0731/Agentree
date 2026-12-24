import { describe, expect, it, vi } from "vitest";
import {
  KIND_INFO,
  cardFiles,
  fetchLatestRelease,
  primaryDownload,
  toLatestRelease,
  type GithubRelease,
} from "../lib/release";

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

describe("macOS 파일", () => {
  const r = toLatestRelease({
    ...RELEASE,
    assets: [
      ...RELEASE.assets,
      asset("Agentree_0.3.2_universal.dmg"),
      asset("Agentree_0.3.2_universal.app.tar.gz"),
      asset("agentree-0.3.2-universal-macos"),
      asset("agentree-0.3.2-universal-macos.tar.gz"),
    ],
  });
  it(".dmg와 CLI 압축만 보여준다", () => {
    expect(primaryDownload(r, "macos")?.name).toBe("Agentree_0.3.2_universal.dmg");
    expect(cardFiles(r).mac?.kind).toBe("macos-dmg");
    expect(cardFiles(r).cli.map((d) => d.kind)).toEqual(["cli-windows", "cli-linux", "cli-macos"]);
    expect(r.downloads.map((d) => d.name)).not.toContain("Agentree_0.3.2_universal.app.tar.gz");
  });
  it("macOS 파일이 없는 Release면 null", () => {
    expect(primaryDownload(toLatestRelease(RELEASE), "macos")).toBeNull();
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

describe("cardFiles", () => {
  it("카드마다 들어갈 파일을 나눈다", () => {
    const f = cardFiles(toLatestRelease(RELEASE));
    expect(f.windows?.name).toBe("Agentree_0.3.2_x64-setup.exe");
    expect(f.deb?.name).toBe("Agentree_0.3.2_amd64.deb");
    expect(f.appImage?.name).toBe("Agentree_0.3.2_amd64.AppImage");
    expect(f.cli.map((d) => d.name)).toEqual([
      "agentree-0.3.2-x86_64-windows.zip",
      "agentree-0.3.2-x86_64-linux.tar.gz",
    ]);
  });

  it("Release를 못 읽으면 모두 비어 있다", () => {
    expect(cardFiles(null)).toEqual({ windows: null, deb: null, appImage: null, mac: null, cli: [] });
  });
});
