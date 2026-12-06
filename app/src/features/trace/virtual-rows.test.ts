import { describe, expect, it } from "vitest";

import { visibleRange } from "./virtual-rows";

describe("visibleRange", () => {
  it("draws the rows in view plus the overscan", () => {
    expect(visibleRange(400, 200, 1000, 20, 5)).toEqual({ start: 15, end: 35 });
  });
  it("stays within the rows", () => {
    expect(visibleRange(0, 200, 1000, 20, 5)).toEqual({ start: 0, end: 15 });
    expect(visibleRange(19_900, 200, 1000, 20, 5)).toEqual({ start: 990, end: 1000 });
    expect(visibleRange(0, 200, 3, 20, 5)).toEqual({ start: 0, end: 3 });
  });
});
