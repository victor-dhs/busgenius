import { useContext, useEffect, useRef } from "react";

import { PanelVisibleContext } from "./panel-visibility";

/**
 * Calls `fn` immediately then every `intervalMs` while `enabled`, with at most one call in
 * flight. Changing `key` restarts the poll (and calls at once). Timers are cleared on unmount.
 * Inside a hidden panel (PanelVisibleContext) the poll stops, and resumes at once when shown.
 */
export function usePoll<T>(
  fn: () => Promise<T>,
  onResult: (value: T) => void,
  intervalMs: number,
  enabled = true,
  key: unknown = null,
) {
  const visible = useContext(PanelVisibleContext);
  const active = enabled && visible;
  const latest = useRef({ fn, onResult });
  useEffect(() => {
    latest.current = { fn, onResult };
  });

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    let inFlight = false;
    const poll = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const value = await latest.current.fn();
        if (!cancelled) latest.current.onResult(value);
      } catch {
        // Transient failure: the next tick retries.
      } finally {
        inFlight = false;
      }
    };
    void poll();
    const timer = setInterval(() => void poll(), intervalMs);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [intervalMs, active, key]);
}
