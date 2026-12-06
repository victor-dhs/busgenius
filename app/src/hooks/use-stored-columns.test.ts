import { beforeEach, describe, expect, it } from "vitest";

import { loadColumns, toggleColumn } from "./use-stored-columns";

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

describe("loadColumns", () => {
  beforeEach(() => localStorage.clear());

  it("reads the saved columns in table order and drops unknown ones", () => {
    localStorage.setItem("k", JSON.stringify(["c", "x", "a"]));
    expect(loadColumns("k", ALL)).toEqual(["a", "c"]);
  });
  it("returns null when nothing usable is saved", () => {
    expect(loadColumns("k", ALL)).toBeNull();
    localStorage.setItem("k", "[]");
    expect(loadColumns("k", ALL)).toBeNull();
    localStorage.setItem("k", "{oops");
    expect(loadColumns("k", ALL)).toBeNull();
  });
});
