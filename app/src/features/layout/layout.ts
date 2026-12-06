/** Which views the main area shows: both, or one of them on the whole height. */
export type LayoutMode = "both" | "fixed" | "trace";

export interface Layout {
  mode: LayoutMode;
  /** Share of the height given to the fixed view when both are shown. */
  ratio: number;
}

export const DEFAULT_LAYOUT: Layout = { mode: "both", ratio: 0.4 };

/** Smallest height of a view while both are shown, in pixels. */
export const MIN_PANE = 80;

export const STORAGE_KEY = "busgenius.layout";
const VERSION = 1;
const MODES: LayoutMode[] = ["both", "fixed", "trace"];

/** Share of `height` above `y`, keeping both views at least `minPane` pixels high. */
export function ratioAt(y: number, top: number, height: number, minPane = MIN_PANE): number {
  if (height <= 2 * minPane) return 0.5;
  const offset = Math.min(Math.max(y - top, minPane), height - minPane);
  return offset / height;
}

/** Keeps a ratio usable whatever the window height: between 10 % and 90 %. */
export function clampRatio(ratio: number): number {
  return Math.min(Math.max(ratio, 0.1), 0.9);
}

/** Reads the saved layout; anything unreadable falls back to the default. */
export function loadLayout(storage: Storage = localStorage): Layout {
  try {
    const parsed: unknown = JSON.parse(storage.getItem(STORAGE_KEY) ?? "null");
    if (typeof parsed !== "object" || parsed === null) return DEFAULT_LAYOUT;
    const { version, mode, ratio } = parsed as Record<string, unknown>;
    if (version !== VERSION) return DEFAULT_LAYOUT;
    return {
      mode: MODES.includes(mode as LayoutMode) ? (mode as LayoutMode) : DEFAULT_LAYOUT.mode,
      ratio: typeof ratio === "number" ? clampRatio(ratio) : DEFAULT_LAYOUT.ratio,
    };
  } catch {
    return DEFAULT_LAYOUT;
  }
}

export function saveLayout(layout: Layout, storage: Storage = localStorage): void {
  storage.setItem(STORAGE_KEY, JSON.stringify({ version: VERSION, ...layout }));
}
