import { createContext } from "react";

import type { DatabasesState } from "./use-databases";

/** The DBC files in use, for the panels. */
export const DatabasesContext = createContext<DatabasesState | null>(null);
