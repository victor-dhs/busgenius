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
