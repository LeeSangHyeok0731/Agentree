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
