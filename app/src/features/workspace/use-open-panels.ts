import type { DockviewApi } from "dockview-react";
import { useEffect, useState } from "react";

/** Ids of the panels open in the workspace, kept up to date as panels open and close. */
export function useOpenPanels(api: DockviewApi | null): ReadonlySet<string> {
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());

  useEffect(() => {
    if (!api) return;
    const update = () => setOpen(new Set(api.panels.map((p) => p.id)));
    update();
    const subscriptions = [
      api.onDidAddPanel(update),
      api.onDidRemovePanel(update),
      api.onDidLayoutFromJSON(update),
    ];
    return () => subscriptions.forEach((s) => s.dispose());
  }, [api]);

  return open;
}
