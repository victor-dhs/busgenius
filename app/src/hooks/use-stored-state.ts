import { useEffect, useState } from "react";

/** State kept as JSON in local storage; `parse` turns what was saved into a value, or null. */
export function useStoredState<T>(
  storageKey: string,
  initial: T,
  parse: (raw: unknown) => T | null,
) {
  const [value, setValue] = useState<T>(() => {
    try {
      return parse(JSON.parse(localStorage.getItem(storageKey) ?? "null")) ?? initial;
    } catch {
      return initial;
    }
  });
  useEffect(() => localStorage.setItem(storageKey, JSON.stringify(value)), [storageKey, value]);
  return [value, setValue] as const;
}
