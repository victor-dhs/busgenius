import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

/** Snapshot returned by the `get_stats` Tauri command. */
export interface Stats {
  framesRx: number;
  framesPerSec: number;
  errors: number;
  generatorRunning: boolean;
}

/**
 * Polls `get_stats` every `intervalMs` (ADR-001: the UI reads snapshots, the backend
 * never pushes frames one by one). A call is skipped while the previous one is pending.
 */
export function useStats(intervalMs = 100) {
  const [stats, setStats] = useState<Stats | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    let inFlight = false;

    const poll = async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const next = await invoke<Stats>("get_stats");
        if (!cancelled) {
          setStats(next);
          setError(null);
        }
      } catch (e) {
        if (!cancelled) setError(String(e));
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
  }, [intervalMs]);

  return { stats, error };
}
