import { describe, expect, it } from "vitest";

import { clampStart, followWindow, rowsForHeight, scrollBy, wheelRows } from "./window-position";

describe("window-position", () => {
  it("clamps the start inside the available rows", () => {
    expect(clampStart(-5, 10, 100, 40)).toBe(10);
    expect(clampStart(90, 10, 100, 40)).toBe(60);
    expect(clampStart(20, 10, 30, 40)).toBe(10);
  });
  it("scrolls by a number of rows within bounds", () => {
    expect(scrollBy(50, 3, 10, 100, 40)).toBe(53);
    expect(scrollBy(59, 3, 10, 100, 40)).toBe(60);
    expect(scrollBy(11, -3, 10, 100, 40)).toBe(10);
  });
});

describe("followWindow", () => {
  it("keeps start and reports nothing when rows are still available", () => {
    expect(followWindow(50, 10, 100, 40)).toEqual({ start: 50, overwritten: 0 });
  });
  it("moves start up to first and reports the overwritten frames", () => {
    expect(followWindow(5, 12, 100, 40)).toEqual({ start: 12, overwritten: 7 });
  });
  it("clamps start down without reporting overwritten frames", () => {
    expect(followWindow(95, 10, 100, 40)).toEqual({ start: 60, overwritten: 0 });
  });
});

describe("rowsForHeight", () => {
  it("fills the height under the header row", () => {
    expect(rowsForHeight(420, 20)).toBe(20);
    expect(rowsForHeight(439, 20)).toBe(20);
  });
  it("keeps at least one row", () => {
    expect(rowsForHeight(0, 20)).toBe(1);
    expect(rowsForHeight(25, 20)).toBe(1);
  });
});

describe("wheelRows", () => {
  it("adds small deltas up to whole rows", () => {
    expect(wheelRows(0, 8, 0, 20)).toEqual({ rows: 0, rest: 8 });
    expect(wheelRows(8, 15, 0, 20)).toEqual({ rows: 1, rest: 3 });
    expect(wheelRows(0, -45, 0, 20)).toEqual({ rows: -2, rest: -5 });
  });
  it("counts lines as rows", () => {
    expect(wheelRows(0, 3, 1, 20)).toEqual({ rows: 3, rest: 0 });
  });
});
