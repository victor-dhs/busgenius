import type { DockviewApi } from "dockview-react";
import { CircleX, Database, TriangleAlert } from "lucide-react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { openPanel } from "@/features/workspace/panel-actions";

import type { DatabasesState } from "./use-databases";

interface Props {
  databases: DatabasesState;
  workspace: DockviewApi;
}

/**
 * Top bar button that opens the DBC panel. It also tells how many files are in use and whether
 * something is wrong with them, since the panel can be closed.
 */
export function DatabaseStatus({ databases: state, workspace }: Props) {
  const { t } = useTranslation();
  const failed = state.error !== "" || state.databases.some((d) => d.error !== null);
  const problems = state.conflicts.length > 0 || state.databases.some((d) => d.warnings.length > 0);
  const hint = failed
    ? t("databases.statusFailed")
    : problems
      ? t("databases.statusProblems")
      : t("databases.statusHint");

  return (
    <Button
      variant="outline"
      size="sm"
      title={hint}
      onClick={() => openPanel(workspace, "databases", t("panels.databases.title"))}
    >
      <Database aria-hidden />
      {t("databases.status")}
      {state.databases.length > 0 && <span className="tabular">{state.databases.length}</span>}
      {failed ? (
        <CircleX aria-label={hint} className="text-destructive" />
      ) : (
        problems && <TriangleAlert aria-label={hint} className="text-warn" />
      )}
    </Button>
  );
}
