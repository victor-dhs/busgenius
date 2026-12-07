import type { FixedEntry } from "@/api";

export const FIXED_COLUMNS = [
  "channel",
  "id",
  "kind",
  "dlc",
  "data",
  "period",
  "count",
  "age",
  "time",
] as const;
export type FixedColumn = (typeof FIXED_COLUMNS)[number];

export interface Sort {
  column: FixedColumn;
  descending: boolean;
}

const text = (a: string, b: string) => a.localeCompare(b);
const number = (a: number, b: number) => a - b;

/** Standard ids before extended ones, then by value; error frames (no id) last. */
function compareIds(a: string, b: string): number {
  if (a === "" || b === "") return Number(a === "") - Number(b === "");
  return a.length - b.length || number(parseInt(a, 16), parseInt(b, 16));
}

/** Ascending order of each column. Age grows as the last frame gets older. */
const COMPARE: Record<FixedColumn, (a: FixedEntry, b: FixedEntry) => number> = {
  channel: (a, b) => text(a.interface, b.interface),
  id: (a, b) => compareIds(a.id, b.id),
  kind: (a, b) => text(a.kind, b.kind),
  dlc: (a, b) => number(a.dlc, b.dlc),
  data: (a, b) => text(a.data, b.data),
  period: (a, b) => number(a.periodMs ?? Infinity, b.periodMs ?? Infinity),
  count: (a, b) => number(a.count, b.count),
  age: (a, b) => number(Number(b.time), Number(a.time)),
  time: (a, b) => number(Number(a.time), Number(b.time)),
};

/** The entries in the order of `sort`, ties broken by id; the backend order without a sort. */
export function sortEntries(entries: FixedEntry[], sort: Sort | null): FixedEntry[] {
  if (!sort) return entries;
  const sign = sort.descending ? -1 : 1;
  return [...entries].sort((a, b) => sign * COMPARE[sort.column](a, b) || compareIds(a.id, b.id));
}

/** Next sort when a column header is clicked: ascending, then descending, then none. */
export function nextSort(sort: Sort | null, column: FixedColumn): Sort | null {
  if (sort?.column !== column) return { column, descending: false };
  return sort.descending ? null : { column, descending: true };
}

/** Whether the entry's id or payload contains `query` (hexadecimal, case and spaces ignored). */
export function matchesSearch(entry: FixedEntry, query: string): boolean {
  const q = query.replace(/\s/g, "").toUpperCase();
  if (q === "") return true;
  return entry.id.includes(q) || entry.data.replace(/\s/g, "").includes(q);
}

/** Reads a saved sort; anything unreadable means no sort. */
export function parseSort(raw: unknown): Sort | null {
  if (typeof raw !== "object" || raw === null) return null;
  const { column, descending } = raw as Record<string, unknown>;
  if (!FIXED_COLUMNS.includes(column as FixedColumn) || typeof descending !== "boolean") {
    return null;
  }
  return { column: column as FixedColumn, descending };
}
