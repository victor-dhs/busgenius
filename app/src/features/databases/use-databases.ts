import { useCallback, useEffect, useState } from "react";

import { openDatabases, pickDatabases, removeDatabase, type Databases } from "@/api";

import { loadPaths, savePaths } from "./database-storage";

export interface DatabasesState extends Databases {
  /** Whether files are being chosen, read or removed. */
  busy: boolean;
  /** Why the last action failed, or "". */
  error: string;
  add: () => void;
  reload: (path: string) => void;
  remove: (path: string) => void;
}

/**
 * The DBC files in use. The backend holds them; their paths are kept here, to open them again
 * at the next launch.
 */
export function useDatabases(): DatabasesState {
  const [current, setCurrent] = useState<Databases>({ databases: [], conflicts: [] });
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState("");

  /** Shows and keeps the answer of the backend; null when nothing was changed. */
  const settle = useCallback((answer: Promise<Databases | null>) => {
    answer
      .then((next) => {
        if (!next) return;
        setCurrent(next);
        savePaths(next.databases.map((d) => d.path));
      })
      .catch((e: unknown) => setError(String(e)))
      .finally(() => setBusy(false));
  }, []);

  useEffect(() => settle(openDatabases(loadPaths())), [settle]);

  const run = (action: () => Promise<Databases | null>) => {
    setError("");
    setBusy(true);
    settle(action());
  };

  return {
    ...current,
    busy,
    error,
    add: () =>
      run(async () => {
        const paths = await pickDatabases();
        return paths.length > 0 ? openDatabases(paths) : null;
      }),
    reload: (path) => run(() => openDatabases([path])),
    remove: (path) => run(() => removeDatabase(path)),
  };
}
