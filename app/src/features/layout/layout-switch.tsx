import { PanelBottom, PanelTop, Rows2 } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Segmented } from "@/components/ui/segmented";

import type { LayoutMode } from "./layout";

interface Props {
  mode: LayoutMode;
  onChange: (mode: LayoutMode) => void;
}

/** Picks whether the main area shows both views or only one. */
export function LayoutSwitch({ mode, onChange }: Props) {
  const { t } = useTranslation();
  return (
    <Segmented
      label={t("layout.label")}
      value={mode}
      onChange={onChange}
      options={[
        { value: "fixed", label: t("layout.fixed"), icon: <PanelTop aria-hidden /> },
        { value: "both", label: t("layout.both"), icon: <Rows2 aria-hidden /> },
        { value: "trace", label: t("layout.trace"), icon: <PanelBottom aria-hidden /> },
      ]}
    />
  );
}
