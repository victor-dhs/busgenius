import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { cn } from "@/lib/utils";

/** Rendering rate of the UI, measured with requestAnimationFrame (target: 30 fps or more). */
export function Fps() {
  const { t } = useTranslation();
  const [fps, setFps] = useState(0);

  useEffect(() => {
    let frames = 0;
    let since = performance.now();
    let handle = 0;
    const tick = (now: number) => {
      frames += 1;
      if (now - since >= 1000) {
        setFps(Math.round((frames * 1000) / (now - since)));
        frames = 0;
        since = now;
      }
      handle = requestAnimationFrame(tick);
    };
    handle = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(handle);
  }, []);

  return (
    <span className="font-mono text-[11px]">
      {t("statusBar.ui")}{" "}
      <span className={cn("tabular", fps > 0 && fps < 30 ? "text-warn" : "text-foreground")}>
        {t("statusBar.fps", { fps })}
      </span>
    </span>
  );
}
