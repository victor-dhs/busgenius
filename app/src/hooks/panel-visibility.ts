import { createContext } from "react";

/**
 * Whether the view around is on screen. A workspace panel behind another tab sets it to false,
 * which pauses its polls (see usePoll): a hidden view costs no request and no redraw.
 */
export const PanelVisibleContext = createContext(true);
