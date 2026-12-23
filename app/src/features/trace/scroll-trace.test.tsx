import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { traceTail, traceWindow, type Row, type TraceWindow } from "@/api";

import { ScrollTrace } from "./scroll-trace";

vi.mock("@/api", () => ({ traceTail: vi.fn(), traceWindow: vi.fn() }));

const row = (ordinal: number, extra: Partial<Row> = {}): Row => ({
  ordinal,
  time: "1.000000",
  interface: "virtual:0",
  id: "123",
  kind: "DATA",
  dlc: 2,
  data: "DE AD",
  direction: "Rx",
  ...extra,
});

const snapshot = (rows: Row[], firstOrdinal = 0, endOrdinal = 100): TraceWindow => ({
  filterGeneration: 0,
  firstOrdinal,
  endOrdinal,
  startOrdinal: Math.max(firstOrdinal, endOrdinal - 40),
  truncated: false,
  rows,
});

describe("ScrollTrace", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.mocked(traceTail).mockResolvedValue(
      snapshot([row(98), row(99, { kind: "ERR", id: "", data: "" })]),
    );
    vi.mocked(traceWindow).mockResolvedValue(snapshot([row(98), row(99)]));
  });

  it("shows the live rows and colors error frames", async () => {
    render(<ScrollTrace />);
    expect(screen.getByText("LIVE")).toBeInTheDocument();
    const err = await screen.findByText("ERR");
    expect(err.closest("tr")).toHaveClass("text-destructive");
    expect(screen.getAllByText("DE AD")).toHaveLength(1);
  });

  it("pauses on a position slider and reports overwritten frames", async () => {
    render(<ScrollTrace />);
    await screen.findByText("ERR");
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(screen.getByText("PAUSED")).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Position in the trace" })).toBeInTheDocument();

    // The oldest frames are overwritten while the view stays on them.
    vi.mocked(traceWindow).mockResolvedValue(snapshot([row(110)], 110, 200));
    fireEvent.change(screen.getByRole("slider"), { target: { value: "60" } });
    expect(await screen.findByText("50 frames overwritten")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Resume" }));
    expect(screen.getByText("LIVE")).toBeInTheDocument();
    expect(screen.queryByText(/overwritten/)).not.toBeInTheDocument();
  });

  it("pauses when scrolled up and goes live again at the bottom", async () => {
    render(<ScrollTrace />);
    await screen.findByText("ERR");
    const body = screen.getByRole("table").parentElement!;
    fireEvent.wheel(body, { deltaY: -60 });
    expect(screen.getByText("PAUSED")).toBeInTheDocument();
    expect(screen.getByRole("slider")).toHaveValue("57");

    fireEvent.wheel(body, { deltaY: 2000 });
    fireEvent.wheel(body, { deltaY: 20 });
    expect(screen.getByText("LIVE")).toBeInTheDocument();
  });

  it("hides a column picked off the list and remembers it", async () => {
    const { unmount } = render(<ScrollTrace />);
    await screen.findByText("ERR");
    fireEvent.click(screen.getByRole("button", { name: "Columns" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "Data" }));
    expect(screen.queryByRole("columnheader", { name: "Data" })).not.toBeInTheDocument();
    expect(screen.queryByText("DE AD")).not.toBeInTheDocument();
    unmount();

    render(<ScrollTrace />);
    expect(screen.queryByRole("columnheader", { name: "Data" })).not.toBeInTheDocument();
    expect(screen.getByRole("columnheader", { name: "ID" })).toBeInTheDocument();
  });

  it("says when there is nothing to show", async () => {
    vi.mocked(traceTail).mockResolvedValue(snapshot([]));
    render(<ScrollTrace />);
    expect(await screen.findByText("No frames yet")).toBeInTheDocument();
  });
});
