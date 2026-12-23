import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { Layout } from "./layout";
import { SplitView } from "./split-view";

function renderSplit(layout: Layout, onRatioChange = vi.fn()) {
  render(
    <SplitView
      layout={layout}
      onRatioChange={onRatioChange}
      top={<p>top view</p>}
      bottom={<p>bottom view</p>}
      topLabel="Top"
      bottomLabel="Bottom"
    />,
  );
  return onRatioChange;
}

describe("SplitView", () => {
  it("shows both views with a separator", () => {
    renderSplit({ mode: "both", ratio: 0.4 });
    expect(screen.getByRole("region", { name: "Top" })).toHaveStyle({ height: "40%" });
    expect(screen.getByRole("region", { name: "Bottom" })).toBeVisible();
    expect(screen.getByRole("separator")).toHaveAttribute("aria-valuenow", "40");
  });

  it("hides the other view, but keeps it mounted, when only one is shown", () => {
    renderSplit({ mode: "trace", ratio: 0.4 });
    expect(screen.queryByRole("region", { name: "Top" })).not.toBeInTheDocument();
    expect(screen.getByText("top view")).not.toBeVisible();
    expect(screen.queryByRole("separator")).not.toBeInTheDocument();
  });

  it("resizes with the keyboard and resets on double-click", () => {
    const onRatioChange = renderSplit({ mode: "both", ratio: 0.4 });
    fireEvent.keyDown(screen.getByRole("separator"), { key: "ArrowDown" });
    expect(onRatioChange).toHaveBeenLastCalledWith(0.45);
    fireEvent.doubleClick(screen.getByRole("separator"));
    expect(onRatioChange).toHaveBeenLastCalledWith(0.4);
  });
});
