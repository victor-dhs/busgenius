import type { Status } from "../api";

const TITLES: Record<Status["state"], string> = {
  connected: "CONNECTED",
  adapterLost: "ADAPTER DISCONNECTED (trace kept)",
  disconnected: "DISCONNECTED (trace kept)",
};

export function StatusLine({ status }: { status: Status | null }) {
  if (!status) return <p>...</p>;
  const sources = status.sources
    .map(
      (s) =>
        `${s.name}: bus ${s.busState ?? "n/a"}, ${s.framesRx} frames, ${s.framesPerSec.toFixed(0)} frames/s, ` +
        `${s.overruns} overruns, ${s.errors} driver errors, ${s.tapLost} lost`,
    )
    .join(" | ");
  return (
    <p>
      {TITLES[status.state]}
      {sources && ` - ${sources}`} - trace: {status.trace.received} received, {status.trace.evicted}{" "}
      overwritten, {status.trace.errorFrames} error frames
    </p>
  );
}
