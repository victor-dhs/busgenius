/** Highest CAN identifier (29-bit extended). */
export const MAX_ID = 0x1fffffff;

/** What the id list does: remove the listed ids, or show only them. */
export type IdMode = "hide" | "only";

/** One line of the filter panel's id list: an id or id range, which can be switched off. */
export interface IdRule {
  key: string;
  from: number;
  to: number;
  enabled: boolean;
}

interface Range {
  from: number;
  to: number;
}

/** Parses "100" or "100-1FF" (hexadecimal, optional 0x). Returns null when invalid. */
export function parseIdRange(text: string): Range | null {
  const parts = text.trim().split("-");
  if (parts.length > 2) return null;
  const values = parts.map((p) => {
    const digits = p.trim().replace(/^0x/i, "");
    return /^[0-9a-f]{1,8}$/i.test(digits) ? parseInt(digits, 16) : NaN;
  });
  const from = values[0];
  const to = values[values.length - 1];
  if (Number.isNaN(from) || Number.isNaN(to) || from > to || to > MAX_ID) return null;
  return { from, to };
}

const hex = (n: number) => n.toString(16).toUpperCase();

/** "100" for a single id, "100-1FF" for a range. */
export function formatIdRange({ from, to }: Range): string {
  return from === to ? hex(from) : `${hex(from)}-${hex(to)}`;
}

/** Sorts and merges overlapping or adjacent ranges. */
function merge(ranges: Range[]): Range[] {
  const sorted = [...ranges].sort((a, b) => a.from - b.from);
  const out: Range[] = [];
  for (const r of sorted) {
    const last = out[out.length - 1];
    if (last && r.from <= last.to + 1) last.to = Math.max(last.to, r.to);
    else out.push({ ...r });
  }
  return out;
}

/** `ranges` minus `holes` (both merged). */
function subtract(ranges: Range[], holes: Range[]): Range[] {
  let out = ranges;
  for (const h of holes) {
    out = out.flatMap((r) => {
      if (h.to < r.from || h.from > r.to) return [r];
      const parts: Range[] = [];
      if (h.from > r.from) parts.push({ from: r.from, to: h.from - 1 });
      if (h.to < r.to) parts.push({ from: h.to + 1, to: r.to });
      return parts;
    });
  }
  return out;
}

/**
 * Turns the panel's id list into the backend's (Rust only knows "keep these ranges"):
 * "only" keeps the enabled ranges, "hide" keeps every id around them.
 * Returns "" when nothing is constrained, and null when every id would be hidden.
 */
export function rulesToIdList(rules: IdRule[], mode: IdMode): string | null {
  const listed = merge(rules.filter((r) => r.enabled));
  if (listed.length === 0) return "";
  const result = mode === "only" ? listed : subtract([{ from: 0, to: MAX_ID }], listed);
  if (result.length === 0) return null;
  return result.map(formatIdRange).join(", ");
}
