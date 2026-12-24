export type Platform = "windows" | "linux" | "macos" | "other";

/**
 * 방문자 OS. Windows, Linux, macOS 데스크톱만 구분한다.
 * Android와 ChromeOS는 UA에 Linux가, iPhone과 iPad는 Mac이 들어가므로 먼저 걸러 낸다.
 */
export function detectPlatform(userAgent: string, platform = ""): Platform {
  const s = `${platform} ${userAgent}`.toLowerCase();
  if (/android|iphone|ipad|cros/.test(s)) return "other";
  if (/mac/.test(s)) return "macos";
  if (/windows|win32|win64/.test(s)) return "windows";
  if (/linux|x11/.test(s)) return "linux";
  return "other";
}
