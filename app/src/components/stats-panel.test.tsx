import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { StatsPanel } from "./stats-panel";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const mockedInvoke = vi.mocked(invoke);

describe("StatsPanel", () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  it("shows the stats returned by the backend", async () => {
    mockedInvoke.mockResolvedValue({
      framesRx: 12345,
      framesPerSec: 998.7,
      errors: 0,
      generatorRunning: true,
    });

    render(<StatsPanel />);

    expect(await screen.findByText("12,345")).toBeInTheDocument();
    expect(screen.getByText("999")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Stop" })).toBeEnabled();
    expect(mockedInvoke).toHaveBeenCalledWith("get_stats");
  });

  it("shows backend errors", async () => {
    mockedInvoke.mockRejectedValue("backend unavailable");

    render(<StatsPanel />);

    expect(await screen.findByRole("alert")).toHaveTextContent("backend unavailable");
  });

  it("starts the generator when Start is clicked", async () => {
    mockedInvoke.mockImplementation((command: string) =>
      Promise.resolve(
        command === "get_stats"
          ? { framesRx: 0, framesPerSec: 0, errors: 0, generatorRunning: false }
          : undefined,
      ),
    );

    render(<StatsPanel />);

    const start = screen.getByRole("button", { name: "Start" });
    await waitFor(() => expect(mockedInvoke).toHaveBeenCalledWith("get_stats"));
    fireEvent.click(start);

    await waitFor(() =>
      expect(mockedInvoke).toHaveBeenCalledWith("start_generator", { rateHz: 1000 }),
    );
  });
});
