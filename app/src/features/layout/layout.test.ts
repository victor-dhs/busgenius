import { beforeEach, describe, expect, it } from "vitest";

import { clampRatio, DEFAULT_LAYOUT, loadLayout, ratioAt, saveLayout, STORAGE_KEY } from "./layout";

describe("ratioAt", () => {
  it("gives the share of the height above the pointer", () => {
    expect(ratioAt(300, 100, 800, 80)).toBe(0.25);
  });
  it("keeps both views at least the minimum height", () => {
    expect(ratioAt(110, 100, 800, 80)).toBe(0.1);
    expect(ratioAt(890, 100, 800, 80)).toBe(0.9);
  });
  it("splits in two when there is no room", () => {
    expect(ratioAt(150, 100, 100, 80)).toBe(0.5);
  });
});

describe("clampRatio", () => {
  it("stays between 10 % and 90 %", () => {
    expect(clampRatio(0)).toBe(0.1);
    expect(clampRatio(0.5)).toBe(0.5);
    expect(clampRatio(1)).toBe(0.9);
  });
});

describe("layout storage", () => {
  beforeEach(() => localStorage.clear());

  it("reads back what was saved", () => {
    saveLayout({ mode: "trace", ratio: 0.3 });
    expect(loadLayout()).toEqual({ mode: "trace", ratio: 0.3 });
  });
  it("falls back to the default on unreadable data", () => {
    localStorage.setItem(STORAGE_KEY, "{oops");
    expect(loadLayout()).toEqual(DEFAULT_LAYOUT);
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ version: 1, mode: "nope", ratio: 7 }));
    expect(loadLayout()).toEqual({ mode: "both", ratio: 0.9 });
  });
});
