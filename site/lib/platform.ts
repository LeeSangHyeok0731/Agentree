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
