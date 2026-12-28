import type { Locale } from "../lib/locale";
import type ko from "../messages/ko.json";

// t()에 없는 키를 쓰면 빌드의 타입 검사가 실패한다
declare module "next-intl" {
  interface AppConfig {
    Locale: Locale;
    Messages: typeof ko;
  }
}
