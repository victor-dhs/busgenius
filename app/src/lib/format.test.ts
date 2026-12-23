import { describe, expect, it } from "vitest";

import { formatBitrate, formatCount } from "./format";

describe("formatBitrate", () => {
  it("uses kbit/s below 1 Mbit/s", () => {
    expect(formatBitrate(125000)).toBe("125 kbit/s");
    expect(formatBitrate(500000)).toBe("500 kbit/s");
  });

  it("uses Mbit/s from 1 Mbit/s", () => {
    expect(formatBitrate(1000000)).toBe("1 Mbit/s");
  });
});

describe("formatCount", () => {
  it("rounds and groups thousands", () => {
    expect(formatCount(9120.4)).toBe("9,120");
    expect(formatCount(0)).toBe("0");
  });
});
