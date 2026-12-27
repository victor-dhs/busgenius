import type { IDockviewPanelProps } from "dockview-react";
import { useCallback, useContext, useSyncExternalStore, type ReactNode } from "react";

import { Databases } from "@/features/databases/databases";
import { Filters } from "@/features/filters/filters";
import { FixedTrace } from "@/features/trace/fixed-trace";
import { ScrollTrace } from "@/features/trace/scroll-trace";
import { PanelVisibleContext } from "@/hooks/panel-visibility";

import { SessionContext } from "./session-context";

/** Whether the panel is on screen, rather than behind another tab of its group. */
function usePanelVisible({ api }: IDockviewPanelProps): boolean {
  const subscribe = useCallback(
    (onChange: () => void) => {
      const subscription = api.onDidVisibilityChange(onChange);
      return () => subscription.dispose();
    },
    [api],
  );
  return useSyncExternalStore(subscribe, () => api.isVisible);
}

/** Tells the view inside whether it is shown, so that a hidden one stops polling. */
function Visibility({ props, children }: { props: IDockviewPanelProps; children: ReactNode }) {
  return <PanelVisibleContext value={usePanelVisible(props)}>{children}</PanelVisibleContext>;
}

/** The content of each panel; the tab above it is drawn by dockview. */
export function FiltersPanel(props: IDockviewPanelProps) {
  return (
    <Visibility props={props}>
      <div className="h-full overflow-auto bg-panel p-3">
        <Filters />
      </div>
    </Visibility>
  );
}

export function FixedPanel(props: IDockviewPanelProps) {
  return (
    <Visibility props={props}>
      <div className="h-full overflow-hidden">
        <FixedTrace />
      </div>
    </Visibility>
  );
}

export function TracePanel(props: IDockviewPanelProps) {
  const session = useContext(SessionContext);
  return (
    <Visibility props={props}>
      <div className="h-full overflow-hidden">
        <ScrollTrace key={session} />
      </div>
    </Visibility>
  );
}

export function DatabasesPanel(props: IDockviewPanelProps) {
  return (
    <Visibility props={props}>
      <div className="h-full overflow-auto bg-panel p-3">
        <Databases />
      </div>
    </Visibility>
  );
}
