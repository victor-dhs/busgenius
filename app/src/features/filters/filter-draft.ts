import type { FilterArgs } from "@/api";

import type { IdMode, IdRule } from "./id-rules";

/** Everything the filter panel holds, before it is turned into the backend's arguments. */
export type FilterDraft = Omit<FilterArgs, "ids" | "format" | "direction" | "channels"> & {
  idMode: IdMode;
  rules: IdRule[];
  format: "any" | "standard" | "extended";
  direction: "any" | "rx" | "tx";
  channels: string;
};

/** An empty panel: lets every frame through. */
export const DEFAULT_DRAFT: FilterDraft = {
  idMode: "hide",
  rules: [],
  mask: "",
  format: "any",
  direction: "any",
  kinds: { data: true, remote: true, error: true },
  channels: "",
};

/** A stable text form of a draft, to compare two drafts. */
export function draftKey(draft: FilterDraft): string {
  const { idMode, rules, mask, format, direction, kinds, channels } = draft;
  return JSON.stringify({ idMode, rules, mask, format, direction, kinds, channels });
}
