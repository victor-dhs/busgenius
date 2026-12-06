import { useTranslation } from "react-i18next";

import type { Status } from "@/api";
import { Badge } from "@/components/ui/badge";
import { busStateBadge } from "@/lib/bus-state";
import { formatCount } from "@/lib/format";

export function LiveStats({ status }: { status: Status | null }) {
  const { t } = useTranslation();
  if (!status || status.state === "disconnected") return null;

  const framesPerSec = status.sources.reduce((sum, s) => sum + s.framesPerSec, 0);
  // A single channel for now (M2): show the first source's state.
  const bus = busStateBadge(status.sources[0]?.busState ?? null);

  return (
    <div className="ml-auto flex items-center gap-4">
      <div>
        <span className="text-muted-foreground">{t("liveStats.framesPerSec")} </span>
        <span className="tabular font-mono font-medium">{formatCount(framesPerSec)}</span>
      </div>
      {status.state === "adapterLost" ? (
        <Badge tone="error" dot>
          {t("liveStats.adapterLost")}
        </Badge>
      ) : (
        <Badge tone={bus.tone} dot>
          {t(`busState.${bus.key}`)}
        </Badge>
      )}
    </div>
  );
}
