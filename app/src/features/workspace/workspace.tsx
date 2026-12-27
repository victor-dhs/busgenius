import {
  DockviewReact,
  themeDark,
  type DockviewApi,
  type DockviewReadyEvent,
  type DockviewTheme,
} from "dockview-react";
import "dockview-react/dist/styles/dockview.css";
import "./workspace-theme.css";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { dockMessages } from "./dock-messages";
import { EmptyWorkspace } from "./empty-workspace";
import { keepLayoutSaved, restoreLayout } from "./layout-storage";
import { PANEL_COMPONENTS, PANELS } from "./panels";
import { SessionContext } from "./session-context";
import { useWorkspaceKeys } from "./use-workspace-keys";

/** dockview's dark theme, with the app's own colours laid over it (see workspace-theme.css). */
const THEME: DockviewTheme = {
  ...themeDark,
  name: "busgenius",
  className: `${themeDark.className} dockview-theme-busgenius`,
};

interface Props {
  /** Bumped on each connect; see SessionContext. */
  session: number;
  /** Hands out the workspace's controls, for the "+ Panel" menu of the top bar. */
  onReady?: (api: DockviewApi) => void;
}

/**
 * The main area: every view is a panel that can be dragged by its tab, docked beside or
 * inside another one, resized and closed. The layout is kept from one launch to the next.
 */
export function Workspace({ session, onReady }: Props) {
  const { t } = useTranslation();

  const [api, setApi] = useState<DockviewApi | null>(null);
  const messages = useMemo(() => dockMessages(t), [t]);

  // Saving starts once the last session's layout is back, and stops with the workspace.
  useEffect(() => (api ? keepLayoutSaved(api) : undefined), [api]);
  useWorkspaceKeys(api);

  const ready = ({ api }: DockviewReadyEvent) => {
    restoreLayout(api, (id) => t(PANELS[id].title));
    setApi(api);
    onReady?.(api);
  };

  return (
    <SessionContext value={session}>
      <DockviewReact
        className="h-full"
        theme={THEME}
        components={PANEL_COMPONENTS}
        watermarkComponent={EmptyWorkspace}
        // Pointer events rather than HTML5 drag-and-drop, which WebView2 (Tauri on Windows)
        // handles unreliably: drops refused while the overlay shows, conflict with file drops.
        dndStrategy="pointer"
        messages={messages}
        onReady={ready}
      />
    </SessionContext>
  );
}
