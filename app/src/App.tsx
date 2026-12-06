import { Activity } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { sessionStatus, type Status } from "@/api";
import { Connection } from "@/features/connection/connection";
import { Filters } from "@/features/filters/filters";
import { LayoutSwitch } from "@/features/layout/layout-switch";
import { SplitView } from "@/features/layout/split-view";
import { useLayout } from "@/features/layout/use-layout";
import { Fps } from "@/features/status/fps";
import { LiveStats } from "@/features/status/live-stats";
import { StatusLine } from "@/features/status/status-line";
import { FixedTrace } from "@/features/trace/fixed-trace";
import { ScrollTrace } from "@/features/trace/scroll-trace";
import { usePoll } from "@/hooks/use-poll";

/**
 * Screen layout: top bar (connection), view rail, side panel (filters), main area (fixed view
 * above the trace, resizable) and bottom status bar. Each area scrolls on its own; the window never does.
 */
export default function App() {
  const { t } = useTranslation();
  const [status, setStatus] = useState<Status | null>(null);
  // Bumped on each connect: remounts the trace, which returns to the live tail.
  const [session, setSession] = useState(0);
  usePoll(sessionStatus, setStatus, 100);
  const [layout, setLayout] = useLayout();

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <header className="flex flex-wrap items-center gap-3 border-b bg-panel px-3 py-1.5">
        <div className="flex items-center gap-2 text-[13px] font-semibold">
          <Activity aria-hidden className="size-4 text-primary" />
          busgenius
        </div>
        <Connection
          state={status?.state ?? "disconnected"}
          onConnected={() => setSession((n) => n + 1)}
        />
        <div className="ml-auto flex items-center gap-4">
          <LiveStats status={status} />
          <LayoutSwitch mode={layout.mode} onChange={(mode) => setLayout({ ...layout, mode })} />
        </div>
      </header>

      <div className="flex min-h-0 flex-1">
        <nav aria-label={t("app.views")} className="w-12 shrink-0 border-r bg-panel" />

        <aside
          aria-label={t("app.filters")}
          className="w-72 shrink-0 overflow-auto border-r bg-panel p-3"
        >
          <Filters />
        </aside>

        <main className="min-w-0 flex-1">
          <SplitView
            layout={layout}
            onRatioChange={(ratio) => setLayout({ ...layout, ratio })}
            top={<FixedTrace />}
            bottom={<ScrollTrace key={session} />}
            topLabel={t("app.fixedView")}
            bottomLabel={t("app.trace")}
          />
        </main>
      </div>

      <footer className="flex flex-wrap items-center gap-4 border-t bg-panel px-3 py-1 text-muted-foreground">
        <StatusLine status={status} />
        <div className="ml-auto">
          <Fps />
        </div>
      </footer>
    </div>
  );
}
