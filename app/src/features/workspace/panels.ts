import type { IDockviewPanelProps } from "dockview-react";
import { Funnel, LayoutList, ScrollText, type LucideIcon } from "lucide-react";
import type { FunctionComponent } from "react";

import { FiltersPanel, FixedPanel, TracePanel } from "./panel-views";

/**
 * Themes the "+ Panel" menu groups the views by, in menu order. Coming with the next
 * features: database (DBC, signals), analysis (plots, statistics), transmit, logging.
 */
export const PANEL_THEMES = ["traffic"] as const;
export type PanelTheme = (typeof PANEL_THEMES)[number];

/** Translation key of each theme's heading in the menu. */
export const THEME_TITLES = {
  traffic: "panelThemes.traffic",
} as const satisfies Record<PanelTheme, string>;

/** Every view the workspace can show, one panel each, in the order the menus list them. */
export const PANEL_IDS = ["trace", "fixed", "filters"] as const;
export type PanelId = (typeof PANEL_IDS)[number];

interface PanelInfo {
  theme: PanelTheme;
  icon: LucideIcon;
  /** Translation key of the title, shown on the tab and in the menus. */
  title: string;
  /** Translation key of one sentence saying what the view is for. */
  description: string;
  /** What the panel draws. */
  component: FunctionComponent<IDockviewPanelProps>;
}

/** The catalogue of views: adding an entry here is enough for a new view to show in the menus. */
export const PANELS = {
  trace: {
    theme: "traffic",
    icon: ScrollText,
    title: "panels.trace.title",
    description: "panels.trace.description",
    component: TracePanel,
  },
  fixed: {
    theme: "traffic",
    icon: LayoutList,
    title: "panels.fixed.title",
    description: "panels.fixed.description",
    component: FixedPanel,
  },
  filters: {
    theme: "traffic",
    icon: Funnel,
    title: "panels.filters.title",
    description: "panels.filters.description",
    component: FiltersPanel,
  },
} as const satisfies Record<PanelId, PanelInfo>;

/** dockview looks the panels' content up in this table, by id. */
export const PANEL_COMPONENTS: Record<
  string,
  FunctionComponent<IDockviewPanelProps>
> = Object.fromEntries(PANEL_IDS.map((id) => [id, PANELS[id].component]));

export function isPanelId(id: string): id is PanelId {
  return (PANEL_IDS as readonly string[]).includes(id);
}
