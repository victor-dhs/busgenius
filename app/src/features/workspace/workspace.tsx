import {
  DockviewReact,
  themeDark,
  type DockviewApi,
  type DockviewReadyEvent,
  type DockviewTheme,
} from "dockview-react";
import "dockview-react/dist/styles/dockview.css";
import { useTranslation } from "react-i18next";

import { applyDefaultLayout } from "./default-layout";
import { EmptyWorkspace } from "./empty-workspace";
import { PANEL_COMPONENTS, PANEL_TITLES } from "./panels";
import { SessionContext } from "./session-context";

/** dockview's dark theme, with the app's own colours laid over it (see index.css). */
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
 * inside another one, resized and closed. It opens on the default layout.
 */
export function Workspace({ session, onReady }: Props) {
  const { t } = useTranslation();

  const ready = ({ api }: DockviewReadyEvent) => {
    applyDefaultLayout(api, (id) => t(PANEL_TITLES[id]));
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
        onReady={ready}
      />
    </SessionContext>
  );
}
