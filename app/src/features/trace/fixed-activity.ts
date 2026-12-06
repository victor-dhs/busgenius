import type { FixedEntry } from "@/api";

/** How long a changed byte stays highlighted, in milliseconds. */
export const HIGHLIGHT_MS = 1000;

/** What the fixed view remembers of an id between two snapshots. */
export interface Activity {
  data: string;
  /** When each byte last changed (empty if never since the id appeared). */
  changedAt: number[];
}

export const entryKey = (e: FixedEntry) => `${e.interface}/${e.id}/${e.kind}`;

const bytes = (data: string) => (data === "" ? [] : data.split(" "));

/** Indexes of the bytes that differ between two payloads (an added or removed byte counts). */
export function changedBytes(previous: string, next: string): number[] {
  const a = bytes(previous);
  const b = bytes(next);
  const changed: number[] = [];
  for (let i = 0; i < Math.max(a.length, b.length); i++) if (a[i] !== b[i]) changed.push(i);
  return changed;
}

/** Updates the activity of every id from a new snapshot taken at `now`. */
export function track(
  previous: ReadonlyMap<string, Activity>,
  entries: FixedEntry[],
  now: number,
): Map<string, Activity> {
  const next = new Map<string, Activity>();
  for (const e of entries) {
    const key = entryKey(e);
    const old = previous.get(key);
    if (!old) {
      next.set(key, { data: e.data, changedAt: [] });
      continue;
    }
    const changedAt = [...old.changedAt];
    for (const i of changedBytes(old.data, e.data)) changedAt[i] = now;
    next.set(key, { data: e.data, changedAt });
  }
  return next;
}

/** Whether byte `index` changed less than `HIGHLIGHT_MS` before `now`. */
export function isHighlighted(activity: Activity | undefined, index: number, now: number): boolean {
  const at = activity?.changedAt[index];
  return at !== undefined && now - at < HIGHLIGHT_MS;
}

/** Timestamp of the most recent frame in the snapshot, in seconds; the reference for ages. */
export function latestTime(entries: FixedEntry[]): number {
  return entries.reduce((max, e) => Math.max(max, Number(e.time)), 0);
}

/** Seconds since the entry's last frame, measured against the most recent frame of the bus. */
export function formatAge(time: string, latest: number): string {
  return Math.max(0, latest - Number(time)).toFixed(1);
}
