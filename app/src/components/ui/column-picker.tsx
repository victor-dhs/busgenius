import { Columns3 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";

interface Props<K extends string> {
  columns: readonly { key: K; label: string }[];
  visible: readonly K[];
  onToggle: (column: K) => void;
  className?: string;
}

/** A button opening a list of checkboxes, one per table column. */
export function ColumnPicker<K extends string>({
  columns,
  visible,
  onToggle,
  className,
}: Props<K>) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (
        e instanceof KeyboardEvent ? e.key === "Escape" : !root.current?.contains(e.target as Node)
      )
        setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);

  return (
    <div ref={root} className={cn("relative", className)}>
      <Button variant="ghost" size="sm" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Columns3 aria-hidden />
        {t("columns.title")}
      </Button>
      {open && (
        <fieldset className="absolute right-0 top-full z-20 mt-1 flex min-w-40 flex-col gap-1 rounded-md border bg-panel p-2 shadow-lg">
          <legend className="sr-only">{t("columns.title")}</legend>
          {columns.map((c) => {
            const checked = visible.includes(c.key);
            return (
              <label
                key={c.key}
                className="flex items-center gap-2 rounded px-1 py-0.5 hover:bg-secondary"
              >
                <input
                  type="checkbox"
                  checked={checked}
                  // The last visible column cannot be hidden.
                  disabled={checked && visible.length === 1}
                  onChange={() => onToggle(c.key)}
                  className="size-3.5 accent-primary"
                />
                {c.label}
              </label>
            );
          })}
        </fieldset>
      )}
    </div>
  );
}
