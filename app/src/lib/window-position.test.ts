import { describe, expect, it } from "vitest";

import { clampStart, followWindow, scrollBy } from "./window-position";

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
