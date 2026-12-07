import type { DockviewApi, SerializedDockview } from "dockview-react";

import { applyDefaultLayout } from "./default-layout";
import { isPanelId, type PanelId } from "./panels";

export const STORAGE_KEY = "busgenius.workspace";
/** Bump when the saved shape or the panel ids change in a way old layouts cannot follow. */
const VERSION = 1;
/** Key of the split view that came before the workspace; dropped on first load. */
const FORMER_KEY = "busgenius.layout";

/** Reads the saved layout; anything unreadable, from another version or naming an unknown panel gives null. */
export function loadLayout(storage: Storage = localStorage): SerializedDockview | null {
  storage.removeItem(FORMER_KEY);
  try {
    const parsed: unknown = JSON.parse(storage.getItem(STORAGE_KEY) ?? "null");
    if (typeof parsed !== "object" || parsed === null) return null;
    const { version, layout } = parsed as { version?: unknown; layout?: SerializedDockview };
    if (version !== VERSION || typeof layout !== "object" || layout === null) return null;
    if (typeof layout.grid !== "object" || typeof layout.panels !== "object") return null;
    const panels = Object.values(layout.panels);
    if (!panels.every((p) => isPanelId(p.id) && (p.contentComponent ?? p.id) === p.id)) return null;
    return layout;
  } catch {
    return null;
  }
}

export function saveLayout(api: DockviewApi, storage: Storage = localStorage): void {
  storage.setItem(STORAGE_KEY, JSON.stringify({ version: VERSION, layout: api.toJSON() }));
}

/**
 * Puts back the layout of the last session, or the default one when there is none or it cannot
 * be read. Titles are translated again, in case the language changed since.
 */
export function restoreLayout(
  api: DockviewApi,
  title: (id: PanelId) => string,
  storage: Storage = localStorage,
): void {
  const saved = loadLayout(storage);
  if (saved) {
    try {
      api.fromJSON(saved);
      for (const panel of api.panels) {
        if (isPanelId(panel.id)) panel.api.setTitle(title(panel.id));
      }
      return;
    } catch {
      // Falls through to the default layout.
    }
  }
  applyDefaultLayout(api, title);
}

/** Delay between the last change of the layout and its saving, so a drag saves once. */
export const SAVE_DELAY_MS = 300;

/** Saves the layout after each change (move, resize, open, close); returns the unsubscribe. */
export function keepLayoutSaved(api: DockviewApi, storage: Storage = localStorage): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const flush = () => {
    clearTimeout(timer);
    timer = undefined;
    saveLayout(api, storage);
  };
  const subscription = api.onDidLayoutChange(() => {
    clearTimeout(timer);
    timer = setTimeout(flush, SAVE_DELAY_MS);
  });
  // Closing the window right after a change must not lose it.
  const onHide = () => timer !== undefined && flush();
  window.addEventListener("pagehide", onHide);
  return () => {
    subscription.dispose();
    window.removeEventListener("pagehide", onHide);
    if (timer !== undefined) flush();
  };
}
