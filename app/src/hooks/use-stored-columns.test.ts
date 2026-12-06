import { beforeEach, describe, expect, it } from "vitest";

import { loadColumns, saveColumns, toggleColumn } from "./use-stored-columns";

const ALL = ["a", "b", "c"] as const;

describe("toggleColumn", () => {
  it("hides a column and shows it again at its place", () => {
    expect(toggleColumn(["a", "b", "c"], "b", ALL)).toEqual(["a", "c"]);
    expect(toggleColumn(["a", "c"], "b", ALL)).toEqual(["a", "b", "c"]);
  });
  it("keeps the last visible column", () => {
    expect(toggleColumn(["c"], "c", ALL)).toEqual(["c"]);
  });
});

describe("column storage", () => {
  beforeEach(() => localStorage.clear());

  it("reads back the saved columns", () => {
    saveColumns("k", ["a", "c"], ALL);
    expect(loadColumns("k", ALL)).toEqual(["a", "c"]);
  });
  it("shows a column added to the table after the choice was saved", () => {
    saveColumns("k", ["a"], ["a", "b"]);
    expect(loadColumns("k", ALL)).toEqual(["a", "c"]);
  });
  it("returns null when nothing usable is saved", () => {
    expect(loadColumns("k", ALL)).toBeNull();
    localStorage.setItem("k", JSON.stringify({ hidden: ["a", "b", "c"] }));
    expect(loadColumns("k", ALL)).toBeNull();
    localStorage.setItem("k", "{oops");
    expect(loadColumns("k", ALL)).toBeNull();
    localStorage.setItem("k", JSON.stringify(["a"]));
    expect(loadColumns("k", ALL)).toBeNull();
  });
});
