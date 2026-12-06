import { describe, expect, it } from "vitest";

import { formatIdRange, parseIdRange, rulesToIdList, type IdRule } from "./id-rules";

let n = 0;
const rule = (text: string, enabled = true): IdRule => ({
  key: String(n++),
  ...parseIdRange(text)!,
  enabled,
});

describe("parseIdRange", () => {
  it("reads single ids and ranges in hexadecimal", () => {
    expect(parseIdRange("1ff")).toEqual({ from: 0x1ff, to: 0x1ff });
    expect(parseIdRange(" 0x100 - 1FF ")).toEqual({ from: 0x100, to: 0x1ff });
  });

  it("rejects bad syntax, reversed ranges and ids above 0x1FFFFFFF", () => {
    expect(parseIdRange("ZZZ")).toBeNull();
    expect(parseIdRange("200-100")).toBeNull();
    expect(parseIdRange("20000000")).toBeNull();
    expect(parseIdRange("1-2-3")).toBeNull();
    expect(parseIdRange("")).toBeNull();
  });
});

describe("formatIdRange", () => {
  it("writes upper-case hexadecimal", () => {
    expect(formatIdRange({ from: 0x1a0, to: 0x1a0 })).toBe("1A0");
    expect(formatIdRange({ from: 0x100, to: 0x1ff })).toBe("100-1FF");
  });
});

describe("rulesToIdList", () => {
  it("does not constrain anything with an empty list", () => {
    expect(rulesToIdList([], "only")).toBe("");
    expect(rulesToIdList([], "hide")).toBe("");
  });

  it("shows only the listed ids, merged", () => {
    expect(rulesToIdList([rule("100-1FF"), rule("150-250")], "only")).toBe("100-250");
  });

  it("hides the listed ids by keeping the ranges around them", () => {
    expect(rulesToIdList([rule("100")], "hide")).toBe("0-FF, 101-1FFFFFFF");
    expect(rulesToIdList([rule("100"), rule("180-1FF")], "hide")).toBe(
      "0-FF, 101-17F, 200-1FFFFFFF",
    );
  });

  it("ignores disabled ids", () => {
    expect(rulesToIdList([rule("100", false)], "hide")).toBe("");
    expect(rulesToIdList([rule("100", false), rule("200")], "only")).toBe("200");
  });

  it("reports when every id is hidden", () => {
    expect(rulesToIdList([rule("0-1FFFFFFF")], "hide")).toBeNull();
  });
});
