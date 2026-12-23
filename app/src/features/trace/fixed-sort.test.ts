import { describe, expect, it } from "vitest";

import type { FixedEntry } from "@/api";

import { matchesSearch, nextSort, parseSort, sortEntries } from "./fixed-sort";

const entry = (id: string, extra: Partial<FixedEntry> = {}): FixedEntry => ({
  interface: "virtual:0",
  id,
  kind: "DATA",
  dlc: 8,
  data: "00 11 22",
  count: 1,
  periodMs: 10,
  time: "1.000000",
  ...extra,
});

const ids = (entries: FixedEntry[]) => entries.map((e) => e.id);

describe("sortEntries", () => {
  const entries = [entry("18FEF100"), entry("7FF"), entry(""), entry("010"), entry("100")];

  it("keeps the backend order without a sort", () => {
    expect(sortEntries(entries, null)).toBe(entries);
  });

  it("sorts ids numerically, standard before extended, errors last", () => {
    expect(ids(sortEntries(entries, { column: "id", descending: false }))).toEqual([
      "010",
      "100",
      "7FF",
      "18FEF100",
      "",
    ]);
  });

  it("puts ids without a period last when sorting by period", () => {
    const list = [entry("1", { periodMs: null }), entry("2", { periodMs: 100 }), entry("3")];
    expect(ids(sortEntries(list, { column: "period", descending: false }))).toEqual([
      "3",
      "2",
      "1",
    ]);
  });

  it("sorts by age, the oldest last frame first when descending", () => {
    const list = [
      entry("1", { time: "5.0" }),
      entry("2", { time: "1.0" }),
      entry("3", { time: "9.0" }),
    ];
    expect(ids(sortEntries(list, { column: "age", descending: true }))).toEqual(["2", "1", "3"]);
  });

  it("breaks ties by id", () => {
    const list = [
      entry("300", { count: 5 }),
      entry("100", { count: 5 }),
      entry("200", { count: 9 }),
    ];
    expect(ids(sortEntries(list, { column: "count", descending: true }))).toEqual([
      "200",
      "100",
      "300",
    ]);
  });
});

describe("nextSort", () => {
  it("cycles ascending, descending, then none", () => {
    const asc = nextSort(null, "id");
    expect(asc).toEqual({ column: "id", descending: false });
    const desc = nextSort(asc, "id");
    expect(desc).toEqual({ column: "id", descending: true });
    expect(nextSort(desc, "id")).toBeNull();
    expect(nextSort(desc, "count")).toEqual({ column: "count", descending: false });
  });
});

describe("matchesSearch", () => {
  it("finds an id or bytes, ignoring case and spaces", () => {
    expect(matchesSearch(entry("18FEF100"), "fef1")).toBe(true);
    expect(matchesSearch(entry("100"), "1122")).toBe(true);
    expect(matchesSearch(entry("100"), "11 22")).toBe(true);
    expect(matchesSearch(entry("100"), "ABC")).toBe(false);
    expect(matchesSearch(entry("100"), "  ")).toBe(true);
  });
});

describe("parseSort", () => {
  it("reads a saved sort and rejects anything else", () => {
    expect(parseSort({ column: "count", descending: true })).toEqual({
      column: "count",
      descending: true,
    });
    expect(parseSort({ column: "nope", descending: true })).toBeNull();
    expect(parseSort(null)).toBeNull();
  });
});
