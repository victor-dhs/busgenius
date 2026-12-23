import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

interface Option<T extends string> {
  value: T;
  label: string;
  /** Shown instead of the label, which then names the button for screen readers and tooltips. */
  icon?: ReactNode;
}

interface SegmentedProps<T extends string> {
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  label: string;
  className?: string;
}

/** A single-choice toggle group (radio semantics). */
export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
  className,
}: SegmentedProps<T>) {
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={cn("flex overflow-hidden rounded-md border border-input", className)}
    >
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={o.value === value}
          onClick={() => onChange(o.value)}
          aria-label={o.icon ? o.label : undefined}
          title={o.icon ? o.label : undefined}
          className={cn(
            "flex h-6 flex-1 items-center justify-center px-2 text-xs outline-none transition-colors focus-visible:bg-secondary [&_svg]:size-3.5",
            o.value === value
              ? "bg-secondary text-foreground"
              : "text-muted-foreground hover:text-foreground",
          )}
        >
          {o.icon ?? o.label}
        </button>
      ))}
    </div>
  );
}
