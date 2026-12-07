import { act, render, waitFor } from "@testing-library/react";
import { DockviewReact, type DockviewApi } from "dockview-react";
import { useContext, useEffect } from "react";
import { beforeAll, describe, expect, it, vi } from "vitest";

import { PanelVisibleContext } from "@/hooks/panel-visibility";

import { FixedPanel, TracePanel } from "./panel-views";

/** What each view last heard about being on screen (a hidden panel's content leaves the page). */
const seen: Record<string, boolean> = {};

/** Stands for a view: records whether its panel says it is on screen. */
function Probe({ name }: { name: string }) {
  const visible = useContext(PanelVisibleContext);
  useEffect(() => {
    seen[name] = visible;
  }, [name, visible]);
  return null;
}
vi.mock("@/features/trace/scroll-trace", () => ({ ScrollTrace: () => <Probe name="trace" /> }));
vi.mock("@/features/trace/fixed-trace", () => ({ FixedTrace: () => <Probe name="fixed" /> }));

// jsdom has no ResizeObserver, which dockview needs to size its grid.
beforeAll(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});

describe("panel visibility", () => {
  it("tells a view behind another tab that it is hidden, and shown again when picked", async () => {
    let api: DockviewApi | undefined;
    render(
      <DockviewReact
        components={{ trace: TracePanel, fixed: FixedPanel }}
        onReady={(e) => (api = e.api)}
      />,
    );
    await waitFor(() => expect(api).toBeDefined());
    // Both panels in one group: only the active tab is on screen.
    act(() => {
      api!.addPanel({ id: "trace", component: "trace" });
      api!.addPanel({ id: "fixed", component: "fixed" });
    });
    expect(seen).toEqual({ trace: false, fixed: true });

    act(() => api!.getPanel("trace")!.api.setActive());
    expect(seen).toEqual({ trace: true, fixed: false });
  });
});
