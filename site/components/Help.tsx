import { Fragment } from "react";

/** 키 안내 줄. "키 설명" 묶음은 빈칸 두 개로 나뉘고, 좁으면 묶음 사이에서만 줄을 바꾼다. */
export function Help({ text }: { text: string }) {
  return text.split("  ").map((item, i) => (
    <Fragment key={item}>
      {i > 0 && "  "}
      <span>{item}</span>
    </Fragment>
  ));
}
