import { useTranslation } from "react-i18next";

import type { Status } from "@/api";
import { formatCount } from "@/lib/format";
import { cn } from "@/lib/utils";

const STATE: Record<
  Status["state"],
  { key: "connected" | "disconnected" | "adapterLost"; tone: string }
> = {
  connected: { key: "connected", tone: "text-ok" },
  disconnected: { key: "disconnected", tone: "text-muted-foreground" },
  adapterLost: { key: "adapterLost", tone: "text-destructive" },
};

interface CounterProps {
  label: string;
  value: number;
  /** Colour when the value is not zero (a loss or an error is worth noticing). */
  alert?: string;
}

function Counter({ label, value, alert }: CounterProps) {
  return (
    <span>
      {label}{" "}
      <span className={cn("tabular text-foreground", value > 0 && alert)}>
        {formatCount(value)}
      </span>
    </span>
  );
}

/** Bottom bar: session state, interfaces and the acquisition / trace counters. */
export function StatusLine({ status }: { status: Status | null }) {
  const { t } = useTranslation();
  if (!status) return <span>…</span>;

  const state = STATE[status.state];
  const sum = (pick: (s: Status["sources"][number]) => number) =>
    status.sources.reduce((total, s) => total + pick(s), 0);

  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-0.5 font-mono text-[11px]">
      <span className={cn("font-medium", state.tone)}>● {t(`statusBar.${state.key}`)}</span>
      {status.sources.length > 0 && <span>{status.sources.map((s) => s.name).join(", ")}</span>}
      <Counter label={t("statusBar.received")} value={status.trace.received} />
      <Counter label={t("statusBar.lost")} value={sum((s) => s.tapLost)} alert="text-destructive" />
      <Counter label={t("statusBar.overruns")} value={sum((s) => s.overruns)} alert="text-warn" />
      <Counter label={t("statusBar.driverErrors")} value={sum((s) => s.errors)} alert="text-warn" />
      <Counter label={t("statusBar.errorFrames")} value={status.trace.errorFrames} />
      <Counter label={t("statusBar.overwritten")} value={status.trace.evicted} />
    </div>
  );
}
