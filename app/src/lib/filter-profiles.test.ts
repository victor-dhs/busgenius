import { beforeEach, describe, expect, it } from "vitest";

import { DEFAULT_DRAFT } from "./filter-draft";
import {
  loadProfiles,
  removeProfile,
  saveProfiles,
  STORAGE_KEY,
  upsertProfile,
  type FilterProfile,
} from "./filter-profiles";

const profile = (name: string, mask = ""): FilterProfile => ({
  name,
  draft: { ...DEFAULT_DRAFT, mask },
});

describe("filter profiles", () => {
  beforeEach(() => localStorage.clear());

  it("saves and loads profiles", () => {
    saveProfiles([profile("Engine", "100/7F0")]);
    expect(loadProfiles()).toEqual([profile("Engine", "100/7F0")]);
  });

  it("returns no profile when nothing or garbage is stored", () => {
    expect(loadProfiles()).toEqual([]);
    localStorage.setItem(STORAGE_KEY, "{not json");
    expect(loadProfiles()).toEqual([]);
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ version: 99, profiles: [] }));
    expect(loadProfiles()).toEqual([]);
  });

  it("fills fields missing from an older profile with the defaults", () => {
    localStorage.setItem(
      STORAGE_KEY,
      JSON.stringify({ version: 1, profiles: [{ name: "Old", draft: { mask: "1/1" } }] }),
    );
    expect(loadProfiles()[0].draft).toEqual({ ...DEFAULT_DRAFT, mask: "1/1" });
  });

  it("replaces a profile with the same name and keeps the list sorted", () => {
    let list = upsertProfile([], profile("b"));
    list = upsertProfile(list, profile("a"));
    list = upsertProfile(list, profile("b", "2/2"));
    expect(list.map((p) => [p.name, p.draft.mask])).toEqual([
      ["a", ""],
      ["b", "2/2"],
    ]);
  });

  it("removes a profile by name", () => {
    expect(removeProfile([profile("a"), profile("b")], "a").map((p) => p.name)).toEqual(["b"]);
  });
});
