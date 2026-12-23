import { useEffect, useState } from "react";

/**
 * The visible columns saved under `storageKey`, in the order of `all`; null when nothing usable
 * is saved. The hidden columns are what is stored, so that a column added to a table later
 * shows up even for someone who has already picked columns.
 */
export function loadColumns<K extends string>(
  storageKey: string,
  all: readonly K[],
  storage: Storage = localStorage,
): K[] | null {
  try {
    const parsed: unknown = JSON.parse(storage.getItem(storageKey) ?? "null");
    const hidden = (parsed as { hidden?: unknown } | null)?.hidden;
    if (!Array.isArray(hidden)) return null;
    const visible = all.filter((c) => !hidden.includes(c));
    return visible.length > 0 ? visible : null;
  } catch {
    return null;
  }
}

export function saveColumns<K extends string>(
  storageKey: string,
  visible: readonly K[],
  all: readonly K[],
  storage: Storage = localStorage,
): void {
  const hidden = all.filter((c) => !visible.includes(c));
  storage.setItem(storageKey, JSON.stringify({ hidden }));
}

/** Shows or hides `column`, keeping the order of `all`; the last visible column stays. */
export function toggleColumn<K extends string>(visible: K[], column: K, all: readonly K[]): K[] {
  if (!visible.includes(column)) return all.filter((c) => c === column || visible.includes(c));
  return visible.length > 1 ? visible.filter((c) => c !== column) : visible;
}

/** Columns a table shows, kept in local storage; `hiddenByDefault` start unchecked. */
export function useStoredColumns<K extends string>(
  storageKey: string,
  all: readonly K[],
  hiddenByDefault: readonly K[] = [],
) {
  const [visible, setVisible] = useState(
    () => loadColumns(storageKey, all) ?? all.filter((c) => !hiddenByDefault.includes(c)),
  );
  useEffect(() => saveColumns(storageKey, visible, all), [storageKey, visible, all]);
  const toggle = (column: K) => setVisible((v) => toggleColumn(v, column, all));
  return [visible, toggle] as const;
}
