/** Rows shown by the scrolling trace until its height is known. */
export const DEFAULT_ROWS = 40;

/** Height of a trace row, header included, in pixels. */
export const ROW_HEIGHT = 20;

/** Rows that fit in `height` pixels under a header row; at least one. */
export function rowsForHeight(height: number, rowHeight = ROW_HEIGHT): number {
  return Math.max(1, Math.floor(height / rowHeight) - 1);
}

/** Bounds `start` to `[first, max(first, end - visible)]`. */
export function clampStart(start: number, first: number, end: number, visible: number): number {
  const max = Math.max(first, end - visible);
  return Math.min(Math.max(start, first), max);
}

/** Moves `start` by `deltaRows`, staying within the available rows. */
export function scrollBy(
  start: number,
  deltaRows: number,
  first: number,
  end: number,
  visible: number,
): number {
  return clampStart(start + deltaRows, first, end, visible);
}

/**
 * Start to use after a window result: clamped to the available rows, plus the number of
 * frames overwritten since `start` (when it fell below `first`).
 */
export function followWindow(
  start: number,
  first: number,
  end: number,
  visible: number,
): { start: number; overwritten: number } {
  return {
    start: clampStart(start, first, end, visible),
    overwritten: Math.max(0, first - start),
  };
}

/**
 * Turns a wheel event into whole rows, keeping the remainder for the next event so that a
 * touchpad, which sends many small deltas, scrolls smoothly. `deltaMode` 1 counts lines.
 */
export function wheelRows(
  rest: number,
  deltaY: number,
  deltaMode: number,
  rowHeight = ROW_HEIGHT,
): { rows: number; rest: number } {
  const total = rest + (deltaMode === 1 ? deltaY * rowHeight : deltaY);
  const rows = Math.trunc(total / rowHeight);
  return { rows, rest: total - rows * rowHeight };
}
