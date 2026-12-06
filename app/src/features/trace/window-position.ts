/** Number of rows shown by the scrolling trace. */
export const VISIBLE_ROWS = 40;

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
