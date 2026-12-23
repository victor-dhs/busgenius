import { useEffect, useState } from "react";

/** An on / off setting kept in local storage under `storageKey`. */
export function useStoredFlag(storageKey: string, initial: boolean) {
  const [on, setOn] = useState(() => {
    const saved = localStorage.getItem(storageKey);
    return saved === null ? initial : saved === "true";
  });
  useEffect(() => localStorage.setItem(storageKey, String(on)), [storageKey, on]);
  return [on, setOn] as const;
}
