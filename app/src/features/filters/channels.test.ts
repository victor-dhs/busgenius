import { describe, expect, it } from "vitest";

import { parseChannels } from "./channels";

describe("parseChannels", () => {
  it("accepts commas and spaces", () => {
    expect(parseChannels("0, 1 2")).toEqual([0, 1, 2]);
  });

  it("treats an empty text as all channels", () => {
    expect(parseChannels("  ")).toEqual([]);
  });

  it("rejects non-numbers and values above 255", () => {
    expect(parseChannels("a")).toBeNull();
    expect(parseChannels("256")).toBeNull();
    expect(parseChannels("-1")).toBeNull();
  });
});
