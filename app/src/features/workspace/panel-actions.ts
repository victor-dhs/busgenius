import type { DockviewApi } from "dockview-react";

import type { PanelId } from "./panels";

/**
 * Shows a panel: brings it to the front if it is already open (one of each for now),
 * otherwise opens it to the right of the active panel, or alone in an empty workspace.
 */
export function openPanel(api: DockviewApi, id: PanelId, title: string): void {
  const existing = api.getPanel(id);
  if (existing) {
    existing.api.setActive();
    return;
  }
  const active = api.activePanel;
  api.addPanel({
    id,
    component: id,
    title,
    position: active ? { referencePanel: active.id, direction: "right" } : undefined,
  });
}
