import { describe, expect, it } from "vitest";

import type { FixedEntry } from "@/api";

import {
  changedBytes,
  entryKey,
  formatAge,
  isHighlighted,
  latestTime,
  track,
} from "./fixed-activity";

const entry = (data: string, count: number, periodMs: number | null = 10): FixedEntry => ({
  interface: "virtual:0",
  id: "100",
  kind: "DATA",
  dlc: 2,
  data,
  count,
  periodMs,
  time: "0.000000",
});

describe("changedBytes", () => {
  it("lists the bytes that differ", () => {
    expect(changedBytes("00 11 22", "00 FF 22")).toEqual([1]);
    expect(changedBytes("00 11", "00 11")).toEqual([]);
  });
  it("counts added or removed bytes as changed", () => {
    expect(changedBytes("00", "00 11")).toEqual([1]);
    expect(changedBytes("", "00")).toEqual([0]);
  });
});

describe("track", () => {
  it("highlights a changed byte for a while", () => {
    const first = track(new Map(), [entry("00 11", 1)], 0);
    const second = track(first, [entry("00 FF", 2)], 500);
    const activity = second.get(entryKey(entry("", 0)));
    expect(isHighlighted(activity, 1, 500)).toBe(true);
    expect(isHighlighted(activity, 0, 500)).toBe(false);
    expect(isHighlighted(activity, 1, 1600)).toBe(false);
  });

  it("does not highlight anything when an id first appears", () => {
    const activity = track(new Map(), [entry("00 11", 1)], 0).get(entryKey(entry("", 0)));
    expect(isHighlighted(activity, 0, 0)).toBe(false);
  });
});

describe("age", () => {
  it("counts from the most recent frame of the bus", () => {
    const entries = [
      { ...entry("00", 1), time: "1.000000" },
      { ...entry("00", 1), time: "30.250000" },
    ];
    const latest = latestTime(entries);
    expect(latest).toBe(30.25);
    expect(formatAge("1.000000", latest)).toBe("29.3");
    expect(formatAge("30.250000", latest)).toBe("0.0");
  });
});
