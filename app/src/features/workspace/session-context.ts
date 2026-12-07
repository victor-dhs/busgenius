import { createContext } from "react";

/** Bumped on each connect: the trace panel remounts and returns to the live tail. */
export const SessionContext = createContext(0);
