import { act, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { PanelVisibleContext } from "./panel-visibility";
import { usePoll } from "./use-poll";

function Poller({ fn }: { fn: () => Promise<number> }) {
  usePoll(fn, () => {}, 100);
  return null;
}

describe("usePoll in a panel", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("stops while the panel is hidden and calls at once when it shows again", async () => {
    const fn = vi.fn(() => Promise.resolve(1));
    const { rerender } = render(
      <PanelVisibleContext value={true}>
        <Poller fn={fn} />
      </PanelVisibleContext>,
    );
    await act(() => vi.advanceTimersByTimeAsync(250));
    expect(fn).toHaveBeenCalledTimes(3);

    rerender(
      <PanelVisibleContext value={false}>
        <Poller fn={fn} />
      </PanelVisibleContext>,
    );
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(fn).toHaveBeenCalledTimes(3);

    rerender(
      <PanelVisibleContext value={true}>
        <Poller fn={fn} />
      </PanelVisibleContext>,
    );
    expect(fn).toHaveBeenCalledTimes(4);
  });
});
