import { defineRouting } from "next-intl/routing";
import { LOCALES } from "../lib/locale";

export const routing = defineRouting({ locales: LOCALES, defaultLocale: "en", localePrefix: "always" });
