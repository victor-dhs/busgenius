import { describe, expect, it } from "vitest";

import { effectiveInterface } from "./interface-selection";

const list = [
  { name: "virtual", available: true },
  { name: "pcan:usb1", available: true },
  { name: "pcan:usb2", available: false },
];

describe("effectiveInterface", () => {
  it("keeps a selection that is still listed and available", () => {
    expect(effectiveInterface("pcan:usb1", list)).toBe("pcan:usb1");
  });
  it("falls back to the first available when the selection disappeared", () => {
    expect(effectiveInterface("pcan:usb3", list)).toBe("virtual");
    expect(effectiveInterface("pcan:usb1", [list[0]!])).toBe("virtual");
  });
  it("falls back when the selection is unavailable", () => {
    expect(effectiveInterface("pcan:usb2", list)).toBe("virtual");
  });
  it("is empty without any available interface", () => {
    expect(effectiveInterface("", [])).toBe("");
  });
});
