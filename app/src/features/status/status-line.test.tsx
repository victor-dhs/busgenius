import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { Status } from "@/api";

import { StatusLine } from "./status-line";

const status: Status = {
  state: "connected",
  sources: [
    {
      name: "pcan:usb1",
      busState: "error active",
      framesRx: 1000,
      framesPerSec: 500,
      overruns: 0,
      errors: 0,
      tapLost: 3,
    },
  ],
  trace: { received: 4812330, evicted: 0, filtered: 0, errorFrames: 2 },
};

describe("StatusLine", () => {
  it("shows the state, the interface and grouped counters", () => {
    render(<StatusLine status={status} />);
    expect(screen.getByText("● CONNECTED")).toBeInTheDocument();
    expect(screen.getByText("pcan:usb1")).toBeInTheDocument();
    expect(screen.getByText("4,812,330")).toBeInTheDocument();
  });

  it("highlights lost frames", () => {
    render(<StatusLine status={status} />);
    expect(screen.getByText("3")).toHaveClass("text-destructive");
  });
});
