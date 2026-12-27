import { Activity } from "lucide-react";
import type { DockviewApi } from "dockview-react";
import { useState } from "react";

import { sessionStatus, type Status } from "@/api";
import { Connection } from "@/features/connection/connection";
import { DatabaseStatus } from "@/features/databases/database-status";
import { DatabasesContext } from "@/features/databases/databases-context";
import { useDatabases } from "@/features/databases/use-databases";
import { Fps } from "@/features/status/fps";
import { LiveStats } from "@/features/status/live-stats";
import { StatusLine } from "@/features/status/status-line";
import { PanelMenu } from "@/features/workspace/panel-menu";
import { Workspace } from "@/features/workspace/workspace";
import { usePoll } from "@/hooks/use-poll";

/**
 * Screen layout: top bar (connection), workspace of movable panels (filters, fixed view,
 * trace, DBC files) and bottom status bar. Each panel scrolls on its own; the window never does.
 */
export default function App() {
  const [status, setStatus] = useState<Status | null>(null);
  // Bumped on each connect: remounts the trace, which returns to the live tail.
  const [session, setSession] = useState(0);
  usePoll(sessionStatus, setStatus, 100);
  const [workspace, setWorkspace] = useState<DockviewApi | null>(null);
  const databases = useDatabases();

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
          {workspace && (
            <div className="flex items-center gap-2">
              <DatabaseStatus databases={databases} workspace={workspace} />
              <PanelMenu api={workspace} />
            </div>
          )}
        </div>
      </header>

      <main className="min-h-0 flex-1">
        <DatabasesContext value={databases}>
          <Workspace session={session} onReady={setWorkspace} />
        </DatabasesContext>
      </main>

      <footer className="flex flex-wrap items-center gap-4 border-t bg-panel px-3 py-1 text-muted-foreground">
        <StatusLine status={status} />
        <div className="ml-auto">
          <Fps />
        </div>
      </footer>
    </div>
  );
}
