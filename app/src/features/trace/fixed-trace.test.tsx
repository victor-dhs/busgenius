import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { fixedView, type FixedEntry } from "@/api";

import { FixedTrace } from "./fixed-trace";

vi.mock("@/api", () => ({ fixedView: vi.fn() }));

const entry = (id: string, extra: Partial<FixedEntry> = {}): FixedEntry => ({
  interface: "virtual:0",
  id,
  kind: "DATA",
  dlc: 2,
  data: "DE AD",
  count: 1234,
  periodMs: 10,
  time: "1.000000",
  ...extra,
});

describe("FixedTrace", () => {
  beforeEach(() => localStorage.clear());

  it("shows one line per id with its period and count", async () => {
    vi.mocked(fixedView).mockResolvedValue([entry("100"), entry("200", { periodMs: null })]);
    render(<FixedTrace />);
    expect(await screen.findByText("2 ids")).toBeInTheDocument();
    expect(screen.getByText("100").closest("tr")).toHaveTextContent("10.0");
    expect(screen.getAllByText("1,234")).toHaveLength(2);
  });

  it("draws only the rows in view of a long list", async () => {
    vi.mocked(fixedView).mockResolvedValue(
      Array.from({ length: 2000 }, (_, i) => entry(i.toString(16).toUpperCase())),
    );
    render(<FixedTrace />);
    expect(await screen.findByText("2,000 ids")).toBeInTheDocument();
    expect(screen.getAllByRole("row").length).toBeLessThan(100);
  });

  it("highlights the bytes that changed, once asked to", async () => {
    vi.mocked(fixedView)
      .mockResolvedValueOnce([entry("100", { data: "00 11", count: 1 })])
      .mockResolvedValue([entry("100", { data: "00 FF", count: 2 })]);
    render(<FixedTrace />);
    await screen.findByText("FF");
    expect(screen.getByText("FF")).not.toHaveClass("text-warn");
    fireEvent.click(screen.getByRole("switch", { name: "Highlight changes" }));
    await waitFor(() => expect(screen.getByText("FF")).toHaveClass("text-warn"));
    expect(screen.getByText("00")).not.toHaveClass("text-warn");
  });

  it("says when there is nothing to show", async () => {
    vi.mocked(fixedView).mockResolvedValue([]);
    render(<FixedTrace />);
    expect(await screen.findByText("No frames yet")).toBeInTheDocument();
  });
});
