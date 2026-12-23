import { renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { useLatestRequest } from "./use-latest-request";

describe("useLatestRequest", () => {
  it("collapses the keys given while a call runs into the latest one", async () => {
    let release = () => {};
    const fn = vi.fn(
      (key: number) =>
        new Promise<number>((resolve) => {
          release = () => resolve(key);
        }),
    );
    const onResult = vi.fn();
    const { rerender } = renderHook(({ key }) => useLatestRequest(key, fn, onResult), {
      initialProps: { key: 1 },
    });
    rerender({ key: 2 });
    rerender({ key: 3 });
    rerender({ key: 4 });
    expect(fn).toHaveBeenCalledTimes(1);

    release();
    await waitFor(() => expect(fn).toHaveBeenCalledTimes(2));
    expect(fn).toHaveBeenLastCalledWith(4);
    release();
    await waitFor(() => expect(onResult).toHaveBeenLastCalledWith(4));
    expect(fn).toHaveBeenCalledTimes(2);
  });

  it("sends nothing while disabled", () => {
    const fn = vi.fn(() => Promise.resolve(0));
    renderHook(() => useLatestRequest(1, fn, vi.fn(), false));
    expect(fn).not.toHaveBeenCalled();
  });
});
