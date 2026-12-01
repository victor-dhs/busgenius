import { useState } from "react";

import { sessionStatus, type Status } from "./api";
import { Connection } from "./components/connection";
import { Filters } from "./components/filters";
import { FixedTrace } from "./components/fixed-trace";
import { Fps } from "./components/fps";
import { ScrollTrace } from "./components/scroll-trace";
import { StatusLine } from "./components/status-line";
import { usePoll } from "./use-poll";

export default function App() {
  const [status, setStatus] = useState<Status | null>(null);
  // Bumped on each connect: remounts the trace, which returns to the live tail.
  const [session, setSession] = useState(0);
  usePoll(sessionStatus, setStatus, 100);

  return (
    <main>
      <h1>Busgenius</h1>
      <Connection
        state={status?.state ?? "disconnected"}
        onConnected={() => setSession((n) => n + 1)}
      />
      <StatusLine status={status} />
      <Fps />
      <Filters />
      <ScrollTrace key={session} />
      <FixedTrace />
    </main>
  );
}
