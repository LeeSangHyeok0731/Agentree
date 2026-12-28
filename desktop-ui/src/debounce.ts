/** `ms` 동안 다시 부르지 않으면 그때 `f`를 한 번 돌린다. */
export function debounce(f: () => void, ms: number): { call(): void; flush(): boolean; cancel(): void } {
  let timer: ReturnType<typeof setTimeout> | null = null;
  const cancel = (): void => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };
  const run = (): void => {
    cancel();
    f();
  };
  return {
    call() {
      cancel();
      timer = setTimeout(run, ms);
    },
    /** 기다리는 것이 있으면 바로 돌리고 true. */
    flush() {
      if (timer === null) return false;
      run();
      return true;
    },
    cancel,
  };
}
