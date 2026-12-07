import type { IWatermarkPanelProps } from "dockview-react";
import { LayoutGrid, RotateCcw } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";

import { applyDefaultLayout } from "./default-layout";
import { openPanel } from "./panel-actions";
import { PANEL_IDS, PANELS } from "./panels";

/** Shown when every panel is closed: says how to get views back, and offers them directly. */
export function EmptyWorkspace({ containerApi: api }: IWatermarkPanelProps) {
  const { t } = useTranslation();
  return (
    <div className="flex h-full flex-col items-center justify-center gap-3 p-6 text-center">
      <LayoutGrid aria-hidden className="size-8 text-muted-foreground" />
      <div>
        <p className="text-[13px] font-semibold">{t("workspace.emptyTitle")}</p>
        <p className="mt-1 text-muted-foreground">{t("workspace.emptyHint")}</p>
      </div>
      <div className="flex flex-wrap justify-center gap-2">
        {PANEL_IDS.map((id) => {
          const Icon = PANELS[id].icon;
          return (
            <Button
              key={id}
              variant="secondary"
              title={t(PANELS[id].description)}
              onClick={() => openPanel(api, id, t(PANELS[id].title))}
            >
              <Icon aria-hidden />
              {t(PANELS[id].title)}
            </Button>
          );
        })}
      </div>
      <Button
        variant="ghost"
        size="sm"
        onClick={() => applyDefaultLayout(api, (id) => t(PANELS[id].title))}
      >
        <RotateCcw aria-hidden />
        {t("workspace.reset")}
      </Button>
    </div>
  );
}
