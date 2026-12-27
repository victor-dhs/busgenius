import { describe, expect, it } from "vitest";

import type { SignalInfo } from "@/api";

import { defaultPages, isPresent, messageRows, pageChoices, signalBlocks } from "./message-layout";

const signal = (name: string, other: Partial<SignalInfo> = {}): SignalInfo => ({
  name,
  comment: null,
  multiplexed: null,
  startBit: 0,
  length: 8,
  byteOrder: "Intel",
  valueType: "unsigned",
  factor: 1,
  offset: 0,
  range: null,
  unit: "",
  labels: [],
  decodable: true,
  ...other,
});

describe("signalBlocks", () => {
  it("joins the whole bytes of an Intel signal", () => {
    expect(signalBlocks(signal("s", { startBit: 8, length: 16 }))).toEqual([
      { row: 0, start: 8, length: 16 },
    ]);
  });

  it("splits an Intel signal that ends in the middle of a byte", () => {
    // Byte 3, then the four low bits of byte 4, on its right half.
    expect(signalBlocks(signal("s", { startBit: 24, length: 12 }))).toEqual([
      { row: 0, start: 24, length: 8 },
      { row: 0, start: 36, length: 4 },
    ]);
  });

  it("follows a Motorola signal through the bytes", () => {
    // From bit 3 of byte 2 to the end of byte 3.
    const motorola = signal("s", { startBit: 19, length: 12, byteOrder: "Motorola" });
    expect(signalBlocks(motorola)).toEqual([{ row: 0, start: 20, length: 12 }]);
  });

  it("goes on to the next row after eight bytes", () => {
    expect(signalBlocks(signal("s", { startBit: 56, length: 16 }))).toEqual([
      { row: 0, start: 56, length: 8 },
      { row: 1, start: 0, length: 8 },
    ]);
  });

  it("does not draw an unusable signal", () => {
    expect(signalBlocks(signal("s", { length: 1e12, decodable: false }))).toEqual([]);
  });
});

it("gives the bytes of each row", () => {
  expect(messageRows(0)).toEqual([]);
  expect(messageRows(3)).toEqual([3]);
  expect(messageRows(12)).toEqual([8, 4]);
  expect(messageRows(1e12)).toHaveLength(256);
});

describe("multiplexing", () => {
  const signals = [
    signal("Page", { labels: [{ raw: "0", text: "Oil" }] }),
    signal("Pressure", { multiplexed: { multiplexor: 0, values: [[0, 0]] } }),
    signal("Shared", { multiplexed: { multiplexor: 0, values: [[0, 3]] } }),
    signal("Sub", { multiplexed: { multiplexor: 0, values: [[5, 6]] } }),
    signal("Deep", { multiplexed: { multiplexor: 3, values: [[1, 1]] } }),
  ];
  const present = (pages: Record<number, number>) =>
    signals.filter((s) => isPresent(signals, s, pages)).map((s) => s.name);

  it("offers the values that the signals need, and marks those of the search", () => {
    expect(pageChoices(signals, ["Pressure", "Deep"])).toEqual([
      {
        multiplexor: 0,
        options: [
          { value: 0, label: "0 Oil", found: true },
          { value: 5, label: "5-6", found: false },
        ],
      },
      { multiplexor: 3, options: [{ value: 1, label: "1", found: true }] },
    ]);
  });

  it("shows the signals of the chosen page, through nested multiplexors", () => {
    expect(present({ 0: 0, 3: 1 })).toEqual(["Page", "Pressure", "Shared"]);
    expect(present({ 0: 5, 3: 1 })).toEqual(["Page", "Sub", "Deep"]);
  });

  it("starts on the first page, or on the one of a signal that was searched", () => {
    expect(defaultPages(signals, [])).toEqual({ 0: 0, 3: 1 });
    expect(defaultPages(signals, ["Deep"])).toEqual({ 0: 5, 3: 1 });
  });
});
