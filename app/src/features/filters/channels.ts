/**
 * Parses a channel list typed by the user ("0, 1 2"): decimal numbers from 0 to 255 separated by
 * commas or spaces. Returns null when an entry is invalid. An empty text means "all channels".
 */
export function parseChannels(text: string): number[] | null {
  const parts = text.split(/[\s,]+/).filter((p) => p !== "");
  const out: number[] = [];
  for (const p of parts) {
    if (!/^\d+$/.test(p) || Number(p) > 255) return null;
    out.push(Number(p));
  }
  return out;
}
