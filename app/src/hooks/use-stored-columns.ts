import { useEffect, useState } from "react";

/** The saved columns, in the order of `all`; null when nothing usable is saved. */
export function loadColumns<K extends string>(
  storageKey: string,
  all: readonly K[],
  storage: Storage = localStorage,
): K[] | null {
  try {
    const parsed: unknown = JSON.parse(storage.getItem(storageKey) ?? "null");
    if (!Array.isArray(parsed)) return null;
    const visible = all.filter((c) => parsed.includes(c));
    return visible.length > 0 ? visible : null;
  } catch {
    return null;
  }
}

/** Shows or hides `column`, keeping the order of `all`; the last visible column stays. */
export function toggleColumn<K extends string>(visible: K[], column: K, all: readonly K[]): K[] {
  if (!visible.includes(column)) return all.filter((c) => c === column || visible.includes(c));
  return visible.length > 1 ? visible.filter((c) => c !== column) : visible;
}

/** Columns a table shows, kept in local storage under `storageKey`. */
export function useStoredColumns<K extends string>(storageKey: string, all: readonly K[]) {
  const [visible, setVisible] = useState(() => loadColumns(storageKey, all) ?? [...all]);
  useEffect(() => localStorage.setItem(storageKey, JSON.stringify(visible)), [storageKey, visible]);
  const toggle = (column: K) => setVisible((v) => toggleColumn(v, column, all));
  return [visible, toggle] as const;
}
