import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { debounce } from "../src/debounce";

describe("입력이 멈출 때까지 미루기", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("이어서 부르면 마지막 뒤에 한 번만 돈다", () => {
    const f = vi.fn();
    const d = debounce(f, 100);
    d.call();
    vi.advanceTimersByTime(60);
    d.call();
    vi.advanceTimersByTime(60);
    expect(f).not.toHaveBeenCalled();
    vi.advanceTimersByTime(40);
    expect(f).toHaveBeenCalledTimes(1);
  });

  it("flush는 기다리던 것만 바로 돌리고, 나중에 또 돌지 않는다", () => {
    const f = vi.fn();
    const d = debounce(f, 100);
    expect(d.flush()).toBe(false);
    expect(f).not.toHaveBeenCalled();
    d.call();
    expect(d.flush()).toBe(true);
    vi.advanceTimersByTime(200);
    expect(f).toHaveBeenCalledTimes(1);
  });

  it("cancel하면 돌지 않는다", () => {
    const f = vi.fn();
    const d = debounce(f, 100);
    d.call();
    d.cancel();
    d.flush();
    vi.advanceTimersByTime(200);
    expect(f).not.toHaveBeenCalled();
  });
});
