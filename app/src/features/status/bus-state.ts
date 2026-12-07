export type BusTone = "ok" | "warn" | "error" | "neutral";

/** Key of the label under `busState` in the translation files. */
export type BusStateKey = "errorActive" | "errorPassive" | "busOff" | "closed" | "unknown";

/**
 * Badge tone and label for a bus state sent by `session_status` ("error active",
 * "error passive", "bus-off", "closed" or null when unknown).
 */
export function busStateBadge(busState: string | null): { tone: BusTone; key: BusStateKey } {
  switch (busState) {
    case "error active":
      return { tone: "ok", key: "errorActive" };
    case "error passive":
      return { tone: "warn", key: "errorPassive" };
    case "bus-off":
      return { tone: "error", key: "busOff" };
    case "closed":
      return { tone: "neutral", key: "closed" };
    default:
      return { tone: "neutral", key: "unknown" };
  }
}
