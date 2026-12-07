import type { IDockviewPanelProps } from "dockview-react";
import { Funnel, LayoutList, ScrollText, type LucideIcon } from "lucide-react";
import type { FunctionComponent } from "react";

import { FiltersPanel, FixedPanel, TracePanel } from "./panel-views";

/** Every view the workspace can show, one panel each, in the order the menus list them. */
export const PANEL_IDS = ["trace", "fixed", "filters"] as const;
export type PanelId = (typeof PANEL_IDS)[number];

/** Translation key of each panel's title, shown on its tab and in the menus. */
export const PANEL_TITLES = {
  filters: "panels.filters",
  fixed: "panels.fixed",
  trace: "panels.trace",
} as const satisfies Record<PanelId, string>;

/** Icon of each panel in the menus. */
export const PANEL_ICONS: Record<PanelId, LucideIcon> = {
  filters: Funnel,
  fixed: LayoutList,
  trace: ScrollText,
};

/** What each panel draws, by id; dockview looks panels up in this table. */
export const PANEL_COMPONENTS: Record<PanelId, FunctionComponent<IDockviewPanelProps>> = {
  filters: FiltersPanel,
  fixed: FixedPanel,
  trace: TracePanel,
};
