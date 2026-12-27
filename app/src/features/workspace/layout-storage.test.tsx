import { act, render, waitFor } from "@testing-library/react";
import { DockviewReact, type DockviewApi } from "dockview-react";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import { applyDefaultLayout } from "./default-layout";
import {
  keepLayoutSaved,
  loadLayout,
  restoreLayout,
  SAVE_DELAY_MS,
  saveLayout,
  STORAGE_KEY,
} from "./layout-storage";
import { PANEL_COMPONENTS } from "./panels";

vi.mock("./panel-views", () => ({
  DatabasesPanel: () => null,
  FiltersPanel: () => <p>filters content</p>,
  FixedPanel: () => <p>fixed content</p>,
  TracePanel: () => <p>trace content</p>,
}));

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

beforeEach(() => localStorage.clear());
afterEach(() => vi.useRealTimers());

async function renderDock() {
  let api: DockviewApi | undefined;
  render(<DockviewReact components={PANEL_COMPONENTS} onReady={(e) => (api = e.api)} />);
  await waitFor(() => expect(api).toBeDefined());
  return api!;
}

const title = (id: string) => `T:${id}`;

describe("loadLayout", () => {
  it("gives nothing for missing, unreadable or outdated data", () => {
    expect(loadLayout()).toBeNull();
    localStorage.setItem(STORAGE_KEY, "{oops");
    expect(loadLayout()).toBeNull();
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ version: 99, layout: {} }));
    expect(loadLayout()).toBeNull();
  });

  it("refuses a layout naming a panel the app does not know", async () => {
    const api = await renderDock();
    act(() => applyDefaultLayout(api, title));
    const saved = { version: 1, layout: api.toJSON() };
    saved.layout.panels.dbc = { id: "dbc", contentComponent: "dbc" };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(saved));
    expect(loadLayout()).toBeNull();
  });

  it("drops the setting of the former split view", () => {
    localStorage.setItem("busgenius.layout", "{}");
    loadLayout();
    expect(localStorage.getItem("busgenius.layout")).toBeNull();
  });
});

describe("restoreLayout", () => {
  it("opens on the default layout the first time", async () => {
    const api = await renderDock();
    act(() => restoreLayout(api, title));
    expect(api.panels.map((p) => p.id).sort()).toEqual(["filters", "fixed", "trace"]);
    expect(api.groups).toHaveLength(3);
  });

  it("puts back the panels as they were left, with fresh titles", async () => {
    const first = await renderDock();
    act(() => applyDefaultLayout(first, title));
    // The user closes the filters and moves the fixed view next to the trace, as a tab.
    act(() => first.getPanel("filters")!.api.close());
    act(() => first.getPanel("fixed")!.api.moveTo({ group: first.getPanel("trace")!.group }));
    saveLayout(first);

    const second = await renderDock();
    act(() => restoreLayout(second, (id) => `New ${id}`));
    expect(second.panels.map((p) => p.id).sort()).toEqual(["fixed", "trace"]);
    expect(second.groups).toHaveLength(1);
    expect(second.getPanel("trace")!.title).toBe("New trace");
  });

  it("keeps an empty workspace empty", async () => {
    const first = await renderDock();
    act(() => applyDefaultLayout(first, title));
    act(() => [...first.panels].forEach((p) => p.api.close()));
    saveLayout(first);

    const second = await renderDock();
    act(() => restoreLayout(second, title));
    expect(second.panels).toHaveLength(0);
  });

  it("falls back to the default layout when the saved one is unusable", async () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ version: 1, layout: { grid: {}, panels: {} } }),
    );
    const api = await renderDock();
    act(() => restoreLayout(api, title));
    expect(api.panels).toHaveLength(3);
  });
});

describe("keepLayoutSaved", () => {
  it("saves once, shortly after the last change", async () => {
    const api = await renderDock();
    act(() => applyDefaultLayout(api, title));
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const stop = keepLayoutSaved(api);

    act(() => api.getPanel("filters")!.api.close());
    act(() => api.getPanel("fixed")!.api.close());
    // dockview reports layout changes on the next microtask.
    await act(async () => {});
    expect(localStorage.getItem(STORAGE_KEY)).toBeNull();

    vi.advanceTimersByTime(SAVE_DELAY_MS);
    expect(Object.keys(loadLayout()!.panels)).toEqual(["trace"]);
    stop();
  });

  it("saves a pending change when it stops", async () => {
    const api = await renderDock();
    act(() => applyDefaultLayout(api, title));
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const stop = keepLayoutSaved(api);
    act(() => api.getPanel("filters")!.api.close());
    await act(async () => {});
    stop();
    expect(Object.keys(loadLayout()!.panels).sort()).toEqual(["fixed", "trace"]);
  });
});
