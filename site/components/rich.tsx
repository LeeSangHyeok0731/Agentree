import type { ReactNode } from "react";
import { RELEASES_URL } from "../lib/release";

/** 번역 문구 안의 태그. t.rich의 두 번째 인자로 넘긴다. */
export const rich = {
  b: (c: ReactNode) => <b>{c}</b>,
  code: (c: ReactNode) => <code>{c}</code>,
  kbd: (c: ReactNode) => <kbd>{c}</kbd>,
  download: (c: ReactNode) => <a href="#download">{c}</a>,
  releases: (c: ReactNode) => <a href={RELEASES_URL}>{c}</a>,
};
