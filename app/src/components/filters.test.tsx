import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { setFilter } from "@/api";

import { Filters } from "./filters";

vi.mock("@/api", () => ({ setFilter: vi.fn(() => Promise.resolve()) }));

describe("Filters", () => {
  beforeEach(() => vi.mocked(setFilter).mockClear());

  it("sends the typed filter on Apply", async () => {
    render(<Filters />);
    fireEvent.change(screen.getByLabelText("IDs"), { target: { value: "100-1FF" } });
    fireEvent.click(screen.getByRole("radio", { name: "Extended" }));
    fireEvent.click(screen.getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(setFilter).toHaveBeenCalledTimes(1));
    expect(vi.mocked(setFilter).mock.calls[0][0]).toMatchObject({
      ids: "100-1FF",
      format: "extended",
      channels: [],
    });
  });

  it("refuses invalid channels without calling the backend", async () => {
    render(<Filters />);
    fireEvent.change(screen.getByLabelText("Channels"), { target: { value: "abc" } });
    fireEvent.click(screen.getByRole("button", { name: "Apply" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("channels must be numbers");
    expect(setFilter).not.toHaveBeenCalled();
  });

  it("resets every field and the backend filter on Clear", async () => {
    render(<Filters />);
    fireEvent.change(screen.getByLabelText("IDs"), { target: { value: "100" } });
    fireEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(screen.getByLabelText("IDs")).toHaveValue("");
    await waitFor(() =>
      expect(setFilter).toHaveBeenCalledWith(expect.objectContaining({ ids: "" })),
    );
  });
});
