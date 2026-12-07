import type { DockviewApi } from "dockview-react";
import { Check, Plus, RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";

import { applyDefaultLayout } from "./default-layout";
import { openPanel } from "./panel-actions";
import { PANEL_ICONS, PANEL_IDS, PANEL_TITLES } from "./panels";
import { useOpenPanels } from "./use-open-panels";

interface Props {
  api: DockviewApi;
}

/**
 * The "+ Panel" button: lists every view, marks the open ones (choosing one brings it to the
 * front) and offers to go back to the default layout.
 */
export function PanelMenu({ api }: Props) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const shown = useOpenPanels(api);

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

  const run = (action: () => void) => {
    action();
    setOpen(false);
  };

  return (
    <div ref={root} className="relative">
      <Button
        variant="outline"
        size="sm"
        aria-haspopup="menu"
        aria-expanded={open}
        title={t("workspace.addPanelHint")}
        onClick={() => setOpen(!open)}
      >
        <Plus aria-hidden />
        {t("workspace.addPanel")}
      </Button>
      {open && (
        <div
          role="menu"
          aria-label={t("workspace.addPanel")}
          className="absolute right-0 top-full z-20 mt-1 flex min-w-48 flex-col gap-0.5 rounded-md border bg-panel p-1 shadow-lg"
        >
          {PANEL_IDS.map((id) => {
            const Icon = PANEL_ICONS[id];
            const isOpen = shown.has(id);
            return (
              <button
                key={id}
                role="menuitem"
                onClick={() => run(() => openPanel(api, id, t(PANEL_TITLES[id])))}
                className="flex items-center gap-2 rounded px-2 py-1 text-left hover:bg-secondary [&_svg]:size-3.5"
              >
                <Icon aria-hidden className="text-muted-foreground" />
                <span className="flex-1">{t(PANEL_TITLES[id])}</span>
                {isOpen && (
                  <span className="flex items-center gap-1 text-muted-foreground">
                    <Check aria-hidden />
                    {t("workspace.open")}
                  </span>
                )}
              </button>
            );
          })}
          <div role="separator" className="my-0.5 border-t" />
          <button
            role="menuitem"
            onClick={() => run(() => applyDefaultLayout(api, (id) => t(PANEL_TITLES[id])))}
            className="flex items-center gap-2 rounded px-2 py-1 text-left text-muted-foreground hover:bg-secondary hover:text-foreground [&_svg]:size-3.5"
          >
            <RotateCcw aria-hidden />
            {t("workspace.reset")}
          </button>
        </div>
      )}
    </div>
  );
}
