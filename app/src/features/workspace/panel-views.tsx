import { useContext } from "react";

import { Filters } from "@/features/filters/filters";
import { FixedTrace } from "@/features/trace/fixed-trace";
import { ScrollTrace } from "@/features/trace/scroll-trace";

import { SessionContext } from "./session-context";

/** The content of each panel; the tab above it is drawn by dockview. */
export function FiltersPanel() {
  return (
    <div className="h-full overflow-auto bg-panel p-3">
      <Filters />
    </div>
  );
}

export function FixedPanel() {
  return (
    <div className="h-full overflow-hidden">
      <FixedTrace />
    </div>
  );
}

export function TracePanel() {
  const session = useContext(SessionContext);
  return (
    <div className="h-full overflow-hidden">
      <ScrollTrace key={session} />
    </div>
  );
}
