export const STORAGE_KEY = "busgenius.databases";
const VERSION = 1;

/** Paths of the DBC files of the last session; none if what was saved cannot be read. */
export function loadPaths(storage: Storage = localStorage): string[] {
  try {
    const parsed: unknown = JSON.parse(storage.getItem(STORAGE_KEY) ?? "null");
    if (typeof parsed !== "object" || parsed === null) return [];
    const { version, paths } = parsed as { version?: unknown; paths?: unknown };
    if (version !== VERSION || !Array.isArray(paths)) return [];
    return paths.filter((p) => typeof p === "string");
  } catch {
    return [];
  }
}

export function savePaths(paths: string[], storage: Storage = localStorage): void {
  storage.setItem(STORAGE_KEY, JSON.stringify({ version: VERSION, paths }));
}
