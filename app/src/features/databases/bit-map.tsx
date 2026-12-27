import type { SignalInfo } from "@/api";
import { cn } from "@/lib/utils";

import { BYTES_PER_ROW, messageRows, signalBlocks, signalColor } from "./message-layout";

/** Bits a block needs to hold a name: a byte. */
const MIN_NAMED = 8;
const percent = (bits: number) => `${(bits / (BYTES_PER_ROW * 8)) * 100}%`;

interface Props {
  /** In bytes. */
  length: number;
  signals: SignalInfo[];
  /** Positions of the signals to draw. */
  shown: number[];
  /** The signal pointed at: the others fade. */
  active: number | null;
  onActive: (index: number | null) => void;
  onPick: (index: number) => void;
}

/**
 * The bits of a message, eight bytes a row, each byte from bit 7 to bit 0, with the place of the
 * signals in their colours. The list below says the same in words, so screen readers skip it.
 */
export function BitMap({ length, signals, shown, active, onActive, onPick }: Props) {
  const rows = messageRows(length);
  const blocks = shown.flatMap((index) => {
    const own = signalBlocks(signals[index]);
    const widest = Math.max(...own.map((b) => b.length));
    const named = widest >= MIN_NAMED ? own.find((b) => b.length === widest) : undefined;
    return own.map((block) => ({ ...block, index, name: block === named }));
  });

  return (
    <div aria-hidden className="max-h-64 overflow-auto">
      {rows.length === 1 && (
        <div className="grid grid-cols-8 text-center font-mono text-[10px] text-muted-foreground">
          {Array.from({ length: rows[0] }, (_, byte) => (
            <span key={byte}>{byte}</span>
          ))}
        </div>
      )}
      {rows.map((bytes, row) => (
        <div key={row} className="mb-0.5 flex items-center">
          {rows.length > 1 && (
            <span className="w-7 shrink-0 font-mono text-[10px] text-muted-foreground">
              {row * BYTES_PER_ROW}
            </span>
          )}
          <div className="relative h-6 flex-1">
            <div
              className="absolute inset-y-0 rounded bg-secondary/60"
              style={{ width: percent(bytes * 8) }}
            />
            {blocks
              .filter((b) => b.row === row)
              .map(({ index, start, length: bits, name }) => (
                <div
                  key={`${index} ${start}`}
                  title={signals[index].name}
                  onMouseEnter={() => onActive(index)}
                  onMouseLeave={() => onActive(null)}
                  onClick={() => onPick(index)}
                  className={cn(
                    "absolute inset-y-0 cursor-pointer overflow-hidden rounded-sm border border-background px-1 text-[11px] leading-[22px] font-medium whitespace-nowrap text-white transition-opacity [text-shadow:0_0_3px_#000]",
                    active !== null && active !== index && "opacity-30",
                  )}
                  style={{
                    left: percent(start),
                    width: percent(bits),
                    backgroundColor: signalColor(index),
                  }}
                >
                  {name && signals[index].name}
                </div>
              ))}
            {/* Limits between bytes. */}
            {Array.from({ length: bytes - 1 }, (_, i) => (
              <div
                key={i}
                className="pointer-events-none absolute inset-y-0 w-px bg-background/60"
                style={{ left: percent((i + 1) * 8) }}
              />
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}
