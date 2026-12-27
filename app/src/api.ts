import { invoke } from "@tauri-apps/api/core";

export interface InterfaceInfo {
  name: string;
  label: string;
  available: boolean;
}

export interface Interfaces {
  interfaces: InterfaceInfo[];
  message: string | null;
}

export interface SourceStatus {
  name: string;
  busState: string | null;
  framesRx: number;
  framesPerSec: number;
  overruns: number;
  errors: number;
  tapLost: number;
}

export interface Status {
  state: "disconnected" | "connected" | "adapterLost";
  sources: SourceStatus[];
  trace: { received: number; evicted: number; filtered: number; errorFrames: number };
}

export interface Row {
  ordinal: number;
  time: string;
  interface: string;
  id: string;
  kind: string;
  dlc: number;
  data: string;
  direction: string;
}

export interface TraceWindow {
  filterGeneration: number;
  firstOrdinal: number;
  endOrdinal: number;
  startOrdinal: number;
  truncated: boolean;
  rows: Row[];
}

export interface FixedEntry {
  interface: string;
  id: string;
  kind: string;
  dlc: number;
  data: string;
  count: number;
  periodMs: number | null;
  time: string;
}

export interface FilterArgs {
  ids: string;
  mask: string;
  format: string;
  channels: number[];
  direction: string;
  kinds: { data: boolean; remote: boolean; error: boolean };
}

export interface DatabaseInfo {
  path: string;
  name: string;
  /** Why the file gives nothing, if so. */
  error: string | null;
  messages: number;
  signals: number;
  warnings: string[];
}

/** A message that is never used: another file, listed before, has one with the same id. */
export interface DatabaseConflict {
  id: string;
  used: string;
  usedFile: string;
  hidden: string;
  hiddenFile: string;
}

export interface Databases {
  databases: DatabaseInfo[];
  conflicts: DatabaseConflict[];
}

export const listInterfaces = () => invoke<Interfaces>("list_interfaces");

export const connect = (iface: string, bitrate: number, listenOnly: boolean, virtualRate: number) =>
  invoke<void>("connect", { interface: iface, bitrate, listenOnly, virtualRate });

export const disconnect = () => invoke<void>("disconnect");

export const sessionStatus = () => invoke<Status>("session_status");

export const traceTail = (count: number) => invoke<TraceWindow>("trace_tail", { count });

export const traceWindow = (fromOrdinal: number, count: number) =>
  invoke<TraceWindow>("trace_window", { fromOrdinal, count });

export const fixedView = () => invoke<FixedEntry[]>("fixed_view");

export const setFilter = (args: FilterArgs) => invoke<void>("set_filter", { ...args });

/** Shows the system's file dialog; no path when the user cancels. */
export const pickDatabases = () => invoke<string[]>("pick_databases");

/** Adds files; one already in use is read again. */
export const openDatabases = (paths: string[]) => invoke<Databases>("open_databases", { paths });

export const removeDatabase = (path: string) => invoke<Databases>("remove_database", { path });
