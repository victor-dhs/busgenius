import type { SignalInfo } from "@/api";

export const BYTES_PER_ROW = 8;
const BITS_PER_ROW = BYTES_PER_ROW * 8;
/** A file can declare any length: beyond this, the drawing stops. */
const MAX_BYTES = 2048;

const COLORS = [
  "#3987e5",
  "#d95926",
  "#199e70",
  "#c98500",
  "#d55181",
  "#008300",
  "#9085e9",
  "#e66767",
];

/** Colour of the signal at `index`, the same in the drawing and in the list. */
export const signalColor = (index: number) => COLORS[index % COLORS.length];

/** Bits next to each other on a row, counted from the left: bit 7 of the first byte is 0. */
export interface Block {
  row: number;
  start: number;
  length: number;
}

/** Where a signal is when bytes are read from left to right, each from bit 7 to bit 0. */
export function signalBlocks(signal: SignalInfo): Block[] {
  if (!signal.decodable) return [];
  const { startBit, length, byteOrder } = signal;
  const places = Array.from({ length }, (_, i) =>
    // Bits are numbered from the lowest of each byte. Motorola signals go down from their start.
    byteOrder === "Motorola" ? flip(startBit) + i : flip(startBit + i),
  ).sort((a, b) => a - b);
  const blocks: Block[] = [];
  for (const place of places) {
    const row = Math.floor(place / BITS_PER_ROW);
    const start = place % BITS_PER_ROW;
    const last = blocks.at(-1);
    if (last && last.row === row && last.start + last.length === start) last.length += 1;
    else blocks.push({ row, start, length: 1 });
  }
  return blocks;
}

const flip = (bit: number) => bit - (bit % 8) + (7 - (bit % 8));

/** Number of bytes of each row of the drawing. */
export function messageRows(length: number): number[] {
  const bytes = Math.min(length, MAX_BYTES);
  return Array.from({ length: Math.ceil(bytes / BYTES_PER_ROW) }, (_, row) =>
    Math.min(BYTES_PER_ROW, bytes - row * BYTES_PER_ROW),
  );
}

/** Value chosen for each multiplexor, by position of the multiplexor. */
export type Pages = Record<number, number>;

export interface PageChoice {
  multiplexor: number;
  /** `found`: whether the page has a signal named in the search. */
  options: { value: number; label: string; found: boolean }[];
}

/** The values worth choosing for each multiplexor: the first of each range that a signal needs. */
export function pageChoices(signals: SignalInfo[], matches: string[]): PageChoice[] {
  const isFound = (multiplexor: number, value: number) =>
    signals.some(
      ({ name, multiplexed: m }) =>
        matches.includes(name) && m?.multiplexor === multiplexor && accepts(m.values, value),
    );
  const choices = new Map<number, Map<number, string>>();
  for (const { multiplexed } of signals) {
    if (!multiplexed) continue;
    const { multiplexor, values } = multiplexed;
    const options = choices.get(multiplexor) ?? new Map<number, string>();
    choices.set(multiplexor, options);
    for (const [first, last] of values) {
      const text = signals[multiplexor].labels.find((l) => l.raw === String(first))?.text;
      if (first === last) options.set(first, text ? `${first} ${text}` : String(first));
      else if (!options.has(first)) options.set(first, `${first}-${last}`);
    }
  }
  return [...choices].map(([multiplexor, options]) => ({
    multiplexor,
    options: [...options]
      .map(([value, label]) => ({ value, label, found: isFound(multiplexor, value) }))
      .sort((a, b) => a.value - b.value),
  }));
}

/**
 * The pages to show at first: the lowest value of each multiplexor, or one that shows the first
 * signal named in `matches`.
 */
export function defaultPages(signals: SignalInfo[], matches: string[]): Pages {
  const pages: Pages = {};
  for (const { multiplexor, options } of pageChoices(signals, matches)) {
    if (options.length > 0) pages[multiplexor] = options[0].value;
  }
  let signal = signals.find((s) => s.multiplexed && matches.includes(s.name));
  while (signal?.multiplexed) {
    const { multiplexor, values } = signal.multiplexed;
    if (values.length > 0) pages[multiplexor] = values[0][0];
    signal = signals[multiplexor];
  }
  return pages;
}

/** Whether a signal is in the message when its multiplexors have the values of `pages`. */
export function isPresent(signals: SignalInfo[], signal: SignalInfo, pages: Pages): boolean {
  if (!signal.multiplexed) return true;
  const { multiplexor, values } = signal.multiplexed;
  return accepts(values, pages[multiplexor]) && isPresent(signals, signals[multiplexor], pages);
}

const accepts = (ranges: [number, number][], value: number) =>
  ranges.some(([first, last]) => first <= value && value <= last);
