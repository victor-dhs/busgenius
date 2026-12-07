import { useEffect, useRef } from "react";

/**
 * Calls `fn(key)` whenever `key` changes while `enabled`, with at most one call in flight:
 * keys given while a call runs collapse into the latest one, sent when it returns. A fast
 * scroll thus sends a few requests instead of one per wheel event.
 */
export function useLatestRequest<K, T>(
  key: K,
  fn: (key: K) => Promise<T>,
  onResult: (value: T) => void,
  enabled = true,
) {
  const latest = useRef({ fn, onResult });
  useEffect(() => {
    latest.current = { fn, onResult };
  });
  const state = useRef({ busy: false, pending: null as { key: K } | null, alive: true });

  useEffect(() => {
    const s = state.current;
    s.alive = true;
    return () => {
      s.alive = false;
    };
  }, []);

  useEffect(() => {
    if (!enabled) return;
    const s = state.current;
    s.pending = { key };
    if (s.busy) return;
    s.busy = true;
    void (async () => {
      while (s.pending && s.alive) {
        const { key: next } = s.pending;
        s.pending = null;
        try {
          const value = await latest.current.fn(next);
          if (s.alive) latest.current.onResult(value);
        } catch {
          // The next key, or the next periodic refresh, retries.
        }
      }
      s.busy = false;
    })();
  }, [key, enabled]);
}
