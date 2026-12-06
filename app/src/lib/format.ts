/**
 * Bit rate in a short human form: 250000 → "250 kbit/s", 1000000 → "1 Mbit/s".
 */
export function formatBitrate(bitsPerSec: number): string {
  if (bitsPerSec >= 1_000_000) return `${bitsPerSec / 1_000_000} Mbit/s`;
  return `${bitsPerSec / 1000} kbit/s`;
}

const integer = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });

/** Whole number with thousands separators: 9120.4 → "9,120". */
export function formatCount(value: number): string {
  return integer.format(value);
}
