import { useRef, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { cn } from "@/lib/utils";

import { clampRatio, DEFAULT_LAYOUT, ratioAt, type Layout } from "./layout";

interface Props {
  layout: Layout;
  onRatioChange: (ratio: number) => void;
  top: ReactNode;
  bottom: ReactNode;
  topLabel: string;
  bottomLabel: string;
}

/**
 * Two views stacked with a draggable separator; in the "fixed" or "trace" mode one of them
 * takes the whole height. Both stay mounted so that they keep their state when hidden.
 */
export function SplitView({ layout, onRatioChange, top, bottom, topLabel, bottomLabel }: Props) {
  const { t } = useTranslation();
  const container = useRef<HTMLDivElement>(null);
  const { mode, ratio } = layout;

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId) || !container.current) return;
    const rect = container.current.getBoundingClientRect();
    onRatioChange(ratioAt(e.clientY, rect.top, rect.height));
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const step = e.key === "ArrowUp" ? -0.05 : e.key === "ArrowDown" ? 0.05 : 0;
    if (step === 0) return;
    e.preventDefault();
    onRatioChange(clampRatio(ratio + step));
  };

  return (
    <div ref={container} className="flex h-full min-h-0 flex-col">
      <section
        aria-label={topLabel}
        hidden={mode === "trace"}
        style={mode === "both" ? { height: `${ratio * 100}%` } : undefined}
        className={cn("min-h-0 overflow-hidden", mode === "fixed" && "flex-1")}
      >
        {top}
      </section>
      {mode === "both" && (
        <div
          role="separator"
          aria-orientation="horizontal"
          aria-label={t("layout.separator")}
          aria-valuenow={Math.round(ratio * 100)}
          aria-valuemin={10}
          aria-valuemax={90}
          tabIndex={0}
          title={t("layout.separatorHint")}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onDoubleClick={() => onRatioChange(DEFAULT_LAYOUT.ratio)}
          onKeyDown={onKeyDown}
          className="relative h-1 shrink-0 cursor-row-resize touch-none border-y bg-panel outline-none hover:bg-primary/40 focus-visible:bg-primary/60"
        />
      )}
      <section
        aria-label={bottomLabel}
        hidden={mode === "fixed"}
        className="min-h-0 flex-1 overflow-hidden"
      >
        {bottom}
      </section>
    </div>
  );
}
