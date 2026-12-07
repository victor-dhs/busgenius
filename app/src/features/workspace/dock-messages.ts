import type { DockviewMessages, Position } from "dockview-react";
import type { TFunction } from "i18next";

/**
 * What dockview says to screen readers and on its own buttons, through the app's translations
 * rather than its built-in English.
 */
export function dockMessages(t: TFunction): DockviewMessages {
  const where = (position: Position, target: string) => t(`dock.where.${position}`, { target });
  return {
    panelOpened: (title) => t("dock.panelOpened", { title }),
    panelClosed: (title) => t("dock.panelClosed", { title }),
    groupMaximized: (title) => t("dock.groupMaximized", { title }),
    groupRestored: (title) => t("dock.groupRestored", { title }),
    groupFloated: (title) => t("dock.groupFloated", { title }),
    groupDocked: (title) => t("dock.groupDocked", { title }),
    groupPoppedOut: (title) => t("dock.groupPoppedOut", { title }),
    closeTab: (title) => t("dock.closeTab", { title }),
    closeTabPlain: () => t("dock.closeTabPlain"),
    movePickTarget: (source, target, current, total) =>
      t("dock.movePickTarget", { source, target, current, total }),
    movePickEdge: (position, target) => t("dock.movePickEdge", { where: where(position, target) }),
    moveCommitted: (source, target, position) =>
      t("dock.moveCommitted", { source, where: where(position, target) }),
    moveCancelled: () => t("dock.moveCancelled"),
    moveNotAllowed: () => t("dock.moveNotAllowed"),
    moveFloated: (source) => t("dock.moveFloated", { source }),
  };
}
