import type { DockviewApi } from "dockview-react";
import { Check, Plus, RotateCcw } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";

import { applyDefaultLayout } from "./default-layout";
import { openPanel } from "./panel-actions";
import { PANEL_IDS, PANEL_THEMES, PANELS, THEME_TITLES } from "./panels";
import { useOpenPanels } from "./use-open-panels";
import { WORKSPACE_KEYS } from "./use-workspace-keys";

interface Props {
  api: DockviewApi;
}

/**
 * The "+ Panel" button: lists every view by theme, marks the open ones (choosing one brings it to the
 * front) and offers to go back to the default layout.
 */
export function PanelMenu({ api }: Props) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const shown = useOpenPanels(api);

  // Opening moves the focus into the menu, so it can be used with the arrows straight away.
  useEffect(() => {
    if (open) menu.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (e instanceof globalThis.KeyboardEvent) {
        if (e.key !== "Escape") return;
        setOpen(false);
        trigger.current?.focus();
      } else if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("pointerdown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("pointerdown", close);
      document.removeEventListener("keydown", close);
    };
  }, [open]);

  /** Arrows, Home and End move between the items; Tab leaves the menu and closes it. */
  const onMenuKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Tab") {
      setOpen(false);
      return;
    }
    const items = [...(menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];
    const current = items.indexOf(document.activeElement as HTMLElement);
    const next =
      e.key === "ArrowDown"
        ? (current + 1) % items.length
        : e.key === "ArrowUp"
          ? (current - 1 + items.length) % items.length
          : e.key === "Home"
            ? 0
            : e.key === "End"
              ? items.length - 1
              : -1;
    if (next < 0) return;
    e.preventDefault();
    items[next]?.focus();
  };

  const run = (action: () => void) => {
    action();
    setOpen(false);
  };

  return (
    <div ref={root} className="relative">
      <Button
        ref={trigger}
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
          ref={menu}
          role="menu"
          onKeyDown={onMenuKeyDown}
          aria-label={t("workspace.addPanel")}
          className="absolute right-0 top-full z-20 mt-1 flex min-w-64 flex-col gap-0.5 rounded-md border bg-panel p-1 shadow-lg"
        >
          {PANEL_THEMES.map((theme) => (
            <div
              key={theme}
              role="group"
              aria-label={t(THEME_TITLES[theme])}
              className="flex flex-col gap-0.5"
            >
              <div className="px-2 pt-1 pb-0.5 text-[10px] font-semibold tracking-wide text-muted-foreground uppercase">
                {t(THEME_TITLES[theme])}
              </div>
              {PANEL_IDS.filter((id) => PANELS[id].theme === theme).map((id) => {
                const Icon = PANELS[id].icon;
                const isOpen = shown.has(id);
                return (
                  <button
                    key={id}
                    role="menuitem"
                    title={t(PANELS[id].description)}
                    onClick={() => run(() => openPanel(api, id, t(PANELS[id].title)))}
                    className="flex items-center gap-2 rounded px-2 py-1 text-left hover:bg-secondary focus-visible:bg-secondary focus-visible:outline-none [&_svg]:size-3.5"
                  >
                    <Icon aria-hidden className="text-muted-foreground" />
                    <span className="flex-1">{t(PANELS[id].title)}</span>
                    {isOpen && (
                      <span className="flex items-center gap-1 text-muted-foreground">
                        <Check aria-hidden />
                        {t("workspace.open")}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          ))}
          <div role="separator" className="my-0.5 border-t" />
          <button
            role="menuitem"
            onClick={() => run(() => applyDefaultLayout(api, (id) => t(PANELS[id].title)))}
            className="flex items-center gap-2 rounded px-2 py-1 text-left text-muted-foreground hover:bg-secondary hover:text-foreground focus-visible:bg-secondary focus-visible:text-foreground focus-visible:outline-none [&_svg]:size-3.5"
          >
            <RotateCcw aria-hidden />
            {t("workspace.reset")}
          </button>
          <div role="separator" className="my-0.5 border-t" />
          <dl
            aria-label={t("workspace.keys.title")}
            className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 px-2 py-1 text-[11px] text-muted-foreground"
          >
            {(
              [
                ["tabs", `${WORKSPACE_KEYS.nextTab} / ${WORKSPACE_KEYS.prevTab}`],
                ["panels", `${WORKSPACE_KEYS.nextPanel} / ${WORKSPACE_KEYS.prevPanel}`],
                ["menu", "↑ ↓ Esc"],
              ] as const
            ).map(([key, keys]) => (
              <div key={key} className="contents">
                <dt className="font-mono whitespace-nowrap">{keys}</dt>
                <dd>{t(`workspace.keys.${key}`)}</dd>
              </div>
            ))}
          </dl>
        </div>
      )}
    </div>
  );
}
