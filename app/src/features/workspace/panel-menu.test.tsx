import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { DockviewApi } from "dockview-react";
import { beforeAll, describe, expect, it, vi } from "vitest";

import { openPanel } from "./panel-actions";
import { PanelMenu } from "./panel-menu";
import { Workspace } from "./workspace";

vi.mock("./panel-views", () => ({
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

async function renderWorkspace() {
  let api: DockviewApi | undefined;
  render(<Workspace session={0} onReady={(a) => (api = a)} />);
  await waitFor(() => expect(api).toBeDefined());
  return api!;
}

function renderMenu(api: DockviewApi) {
  render(<PanelMenu api={api} />);
  fireEvent.click(screen.getByRole("button", { name: /Panel/ }));
  return screen.getByRole("menu");
}

const closeAll = (api: DockviewApi) => act(() => [...api.panels].forEach((p) => p.api.close()));

describe("openPanel", () => {
  it("brings an open panel to the front instead of opening it twice", async () => {
    const api = await renderWorkspace();
    act(() => api.getPanel("trace")!.api.setActive());
    act(() => openPanel(api, "filters", "Filters"));
    expect(api.panels).toHaveLength(3);
    expect(api.activePanel?.id).toBe("filters");
  });

  it("opens a closed panel in a new group beside the active one", async () => {
    const api = await renderWorkspace();
    act(() => api.getPanel("filters")!.api.close());
    act(() => api.getPanel("trace")!.api.setActive());
    act(() => openPanel(api, "filters", "Filters"));
    expect(api.getPanel("filters")).toBeDefined();
    expect(api.groups).toHaveLength(3);
    expect(api.getPanel("filters")!.group).not.toBe(api.getPanel("trace")!.group);
  });
});

describe("PanelMenu", () => {
  it("lists every view and marks the open ones", async () => {
    const api = await renderWorkspace();
    act(() => api.getPanel("fixed")!.api.close());
    const menu = renderMenu(api);
    const items = within(menu).getAllByRole("menuitem");
    expect(items.map((i) => i.textContent)).toEqual([
      "Traceopen",
      "Fixed view",
      "Filtersopen",
      "Reset layout",
    ]);
  });

  it("opens the chosen view and closes the menu", async () => {
    const api = await renderWorkspace();
    act(() => api.getPanel("fixed")!.api.close());
    const menu = renderMenu(api);
    fireEvent.click(within(menu).getByRole("menuitem", { name: /Fixed view/ }));
    expect(api.getPanel("fixed")).toBeDefined();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("goes back to the default layout", async () => {
    const api = await renderWorkspace();
    closeAll(api);
    const menu = renderMenu(api);
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Reset layout" }));
    expect(api.panels.map((p) => p.id).sort()).toEqual(["filters", "fixed", "trace"]);
    expect(api.groups).toHaveLength(3);
  });
});

describe("EmptyWorkspace", () => {
  it("explains what to do once every panel is closed, and reopens a view", async () => {
    const api = await renderWorkspace();
    closeAll(api);
    expect(await screen.findByText("No panel open")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Trace" }));
    expect(api.getPanel("trace")).toBeDefined();
    expect(screen.queryByText("No panel open")).not.toBeInTheDocument();
  });
});
