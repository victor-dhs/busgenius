import { ChevronDown, Info } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { SignalInfo } from "@/api";
import { formatCount } from "@/lib/format";
import { cn } from "@/lib/utils";

/** How the value is computed, e.g. "raw × 0.25 - 40"; null when it is the raw value. */
function formula({ factor, offset }: SignalInfo): string | null {
  if (factor === 1 && offset === 0) return null;
  const scaled = factor === 1 ? "raw" : `raw × ${factor}`;
  return offset === 0 ? scaled : `${scaled} ${offset < 0 ? "-" : "+"} ${Math.abs(offset)}`;
}

/** The button that shows how a signal is coded, in a bubble closed by a click elsewhere. */
function SignalInfoButton({ signal, multiplexor }: Pick<Props, "signal" | "multiplexor">) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const range =
    signal.range && t("databases.range", { min: signal.range[0], max: signal.range[1] });
  const presence = signal.multiplexed?.values
    .map(([first, last]) => (first === last ? first : `${first}-${last}`))
    .join(", ");
  const details = [
    ["position", t("databases.positionValue", { start: signal.startBit, length: signal.length })],
    ["format", `${signal.byteOrder}, ${signal.valueType}`],
    ["formula", formula(signal) ?? t("databases.rawValue")],
    ["limits", range],
    ["presentWhen", multiplexor && `${multiplexor} = ${presence}`],
  ] as const;

  return (
    <div
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setOpen(false);
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") setOpen(false);
      }}
    >
      <button
        type="button"
        aria-expanded={open}
        aria-label={t("databases.details", { name: signal.name })}
        onClick={(e) => {
          // WebKit does not focus a clicked button, and the bubble closes on blur.
          e.currentTarget.focus();
          setOpen(!open);
        }}
        className="flex size-6 items-center justify-center text-muted-foreground hover:text-foreground aria-expanded:text-primary"
      >
        <Info aria-hidden className="size-3.5" />
      </button>
      {open && (
        <div
          tabIndex={-1}
          className="absolute top-full right-0 z-10 w-72 max-w-full rounded-md border bg-secondary px-2.5 py-2 shadow-lg outline-none"
        >
          {signal.comment && (
            <p className="mb-1 break-words whitespace-pre-line">{signal.comment}</p>
          )}
          <dl className="grid grid-cols-[auto_1fr] gap-x-3">
            {details.map(
              ([key, text]) =>
                text && (
                  <div key={key} className="contents">
                    <dt className="text-muted-foreground">{t(`databases.${key}`)}</dt>
                    <dd className="break-words">{text}</dd>
                  </div>
                ),
            )}
          </dl>
        </div>
      )}
    </div>
  );
}

interface Props {
  signal: SignalInfo;
  color: string;
  /** Name of its multiplexor, if any. */
  multiplexor: string | null;
  /** Whether the search found it. */
  found: boolean;
  faded: boolean;
  /** Whether its values are listed. */
  open: boolean;
  onToggle: () => void;
  onActive: (active: boolean) => void;
}

/** A signal: its name and unit, with its named values once unfolded or else its limits. */
export function SignalRow({
  signal,
  color,
  multiplexor,
  found,
  faded,
  open,
  onToggle,
  onActive,
}: Props) {
  const { t } = useTranslation();
  const { labels, range } = signal;
  const name = (
    <>
      <span
        aria-hidden
        className="size-2.5 shrink-0 rounded-sm"
        style={{ backgroundColor: color }}
      />
      <span className={cn("flex-1 text-[13px] font-medium break-all", found && "text-primary")}>
        {signal.name}
      </span>
    </>
  );
  const line = "flex min-w-0 flex-1 items-center gap-2 py-1 pl-1.5 text-left";

  return (
    <li
      onMouseEnter={() => onActive(true)}
      onMouseLeave={() => onActive(false)}
      className={cn("transition-opacity", faded && "opacity-40")}
    >
      <div className="relative flex items-center rounded hover:bg-secondary">
        {labels.length > 0 ? (
          <button type="button" aria-expanded={open} onClick={onToggle} className={line}>
            {name}
            {signal.unit && <span className="shrink-0">{signal.unit}</span>}
            <span className="flex shrink-0 items-center gap-1 text-primary">
              {t("databases.values", {
                count: labels.length,
                formatted: formatCount(labels.length),
              })}
              <ChevronDown aria-hidden className={cn("size-3.5", open && "rotate-180")} />
            </span>
          </button>
        ) : (
          <div className={line}>
            {name}
            <span className="shrink-0">
              {range && (
                <span className="text-muted-foreground">
                  {t("databases.range", { min: range[0], max: range[1] })}{" "}
                </span>
              )}
              {signal.unit}
            </span>
          </div>
        )}
        <SignalInfoButton signal={signal} multiplexor={multiplexor} />
      </div>
      {!signal.decodable && <p className="pl-6 text-warn">{t("databases.undecodable")}</p>}
      {open && labels.length > 0 && (
        <ul className="mb-1.5 ml-[10px] border-l-2 text-[13px]" style={{ borderColor: color }}>
          {labels.map((label, i) => (
            <li key={i} className="flex gap-2.5 px-2 py-0.5 odd:bg-secondary/40">
              <span className="min-w-8 text-right font-mono text-muted-foreground">
                {label.raw}
              </span>
              <span className="min-w-0 break-words">{label.text}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
