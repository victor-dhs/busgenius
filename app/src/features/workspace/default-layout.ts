import type { DockviewApi } from "dockview-react";

import type { PanelId } from "./panels";

/** Width of the filters column, as in the former fixed side panel. */
export const FILTERS_WIDTH = 288;
/** Share of the height given to the fixed view above the trace. */
export const FIXED_SHARE = 0.4;

/**
 * Lays out the panels as the screen looked before the workspace: filters on the left,
 * fixed view above the trace on the right. Clears whatever the workspace showed.
 */
export function applyDefaultLayout(api: DockviewApi, title: (id: PanelId) => string): void {
  api.clear();
  const panel = (id: PanelId) => ({ id, component: id, title: title(id) });

  api.addPanel(panel("fixed"));
  api.addPanel({ ...panel("trace"), position: { referencePanel: "fixed", direction: "below" } });
  api.addPanel({ ...panel("filters"), position: { direction: "left" } });

  api.getPanel("filters")?.group.api.setSize({ width: FILTERS_WIDTH });
  if (api.height > 0) {
    api.getPanel("fixed")?.group.api.setSize({ height: Math.round(api.height * FIXED_SHARE) });
  }
  api.getPanel("trace")?.api.setActive();
}
