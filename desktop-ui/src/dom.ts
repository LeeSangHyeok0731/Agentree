export const el = (id: string) => document.getElementById(id)!;

/** 자리마다 마지막으로 그린 HTML. innerHTML은 브라우저가 고쳐 돌려주므로 비교할 수 없다. */
const drawn = new Map<HTMLElement, string>();

/** 바뀐 때만 다시 그려서 버튼의 포커스와 누르던 자리를 지킨다. */
export function setHtml(target: HTMLElement, html: string): void {
  if (drawn.get(target) === html) return;
  target.innerHTML = html;
  drawn.set(target, html);
}

/** Ctrl, Cmd, Alt와 함께 눌렀는지. 우리 단축키가 아니다. */
export function hasModifier(e: KeyboardEvent): boolean {
  return e.ctrlKey || e.metaKey || e.altKey;
}
