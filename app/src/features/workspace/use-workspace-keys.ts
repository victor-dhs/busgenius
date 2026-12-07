import type { DockviewApi } from "dockview-react";
import { useEffect } from "react";

/** The workspace keys, also listed in the "+ Panel" menu. */
export const WORKSPACE_KEYS = {
  nextTab: "Ctrl+PgDn",
  prevTab: "Ctrl+PgUp",
  nextPanel: "F6",
  prevPanel: "Shift+F6",
} as const;

/** Index `step` places away from `index` in a list of `length`, wrapping round. */
const wrap = (index: number, step: number, length: number) =>
  (((index + step) % length) + length) % length;

/**
 * Switches tabs in the active group (Ctrl+PageDown / Ctrl+PageUp, the same on every keyboard
 * layout) and moves between groups (F6 / Shift+F6), giving the keyboard focus to what it shows.
 */
export function useWorkspaceKeys(api: DockviewApi | null): void {
  useEffect(() => {
    if (!api) return;
    const onKeyDown = (e: KeyboardEvent) => {
      let handled = false;
      if (e.ctrlKey && !e.altKey && !e.shiftKey && (e.key === "PageDown" || e.key === "PageUp")) {
        const group = api.activeGroup;
        const panels = group?.panels ?? [];
        if (group && panels.length > 1) {
          const index = panels.findIndex((p) => p.id === group.activePanel?.id);
          panels[wrap(index, e.key === "PageDown" ? 1 : -1, panels.length)].api.setActive();
        }
        handled = true;
      } else if (e.key === "F6" && !e.ctrlKey && !e.altKey) {
        const groups = api.groups;
        if (groups.length > 0) {
          const index = groups.findIndex((g) => g.id === api.activeGroup?.id);
          groups[wrap(index, e.shiftKey ? -1 : 1, groups.length)].api.setActive();
        }
        handled = true;
      }
      if (!handled) return;
      e.preventDefault();
      // The focus follows, so that the next key (Tab, arrows) acts in the panel just shown.
      api.activeGroup?.element.querySelector<HTMLElement>(".dv-tab.dv-active-tab")?.focus();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [api]);
}
