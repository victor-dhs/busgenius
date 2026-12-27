import { act, render, screen, waitFor } from "@testing-library/react";
import { DockviewReact, type DockviewApi } from "dockview-react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { applyDefaultLayout } from "./default-layout";
import { PANEL_COMPONENTS } from "./panels";
import { Workspace } from "./workspace";

vi.mock("./panel-views", () => ({
  DatabasesPanel: () => <p>databases content</p>,
  FiltersPanel: () => <p>filters content</p>,
  FixedPanel: () => <p>fixed content</p>,
  TracePanel: () => <p>trace content</p>,
}));

// The workspace keeps its layout in local storage: each test starts afresh.
beforeEach(() => localStorage.clear());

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

describe("Workspace", () => {
  it("opens with the filters, fixed view and trace panels", async () => {
    render(<Workspace session={0} />);
    for (const title of ["Filters", "Fixed view", "Trace"]) {
      expect(await screen.findByText(title)).toBeInTheDocument();
    }
    expect(screen.getByText("filters content")).toBeInTheDocument();
    expect(screen.getByText("fixed content")).toBeInTheDocument();
    expect(screen.getByText("trace content")).toBeInTheDocument();
  });

  it("names the close buttons through the app's translations", async () => {
    render(<Workspace session={0} />);
    expect(await screen.findByRole("button", { name: "Close Trace" })).toBeInTheDocument();
  });
});

describe("applyDefaultLayout", () => {
  it("puts the filters on the left and the fixed view above the trace, each in its own group", async () => {
    let api: DockviewApi | undefined;
    render(<DockviewReact components={PANEL_COMPONENTS} onReady={(e) => (api = e.api)} />);
    await waitFor(() => expect(api).toBeDefined());
    act(() => applyDefaultLayout(api!, (id) => id));

    expect(api!.panels.map((p) => p.id).sort()).toEqual(["filters", "fixed", "trace"]);
    expect(api!.groups).toHaveLength(3);

    // Root row: filters, then a column holding the fixed view above the trace.
    const root = api!.toJSON().grid.root as unknown as {
      data: { data: unknown }[];
    };
    const ids = (node: unknown): string[] =>
      JSON.stringify(node)
        .match(/"(filters|fixed|trace)"/g)
        ?.map((s) => s.slice(1, -1)) ?? [];
    expect(root.data).toHaveLength(2);
    expect([...new Set(ids(root.data[0]))]).toEqual(["filters"]);
    expect([...new Set(ids(root.data[1]))]).toEqual(["fixed", "trace"]);
  });

  it("starts over from a clean workspace when applied twice", async () => {
    let api: DockviewApi | undefined;
    render(<DockviewReact components={PANEL_COMPONENTS} onReady={(e) => (api = e.api)} />);
    await waitFor(() => expect(api).toBeDefined());
    act(() => applyDefaultLayout(api!, (id) => id));
    act(() => applyDefaultLayout(api!, (id) => id));
    expect(api!.panels).toHaveLength(3);
    expect(api!.groups).toHaveLength(3);
  });
});
