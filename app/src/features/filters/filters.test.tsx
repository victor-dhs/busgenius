import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { setFilter } from "@/api";

import { Filters } from "./filters";

vi.mock("@/api", () => ({ setFilter: vi.fn(() => Promise.resolve()) }));

const sent = () => vi.mocked(setFilter).mock.calls.at(-1)?.[0];
const toggle = () => screen.getByRole("switch", { name: "Filter on or off" });

function addId(text: string) {
  fireEvent.change(screen.getByLabelText("Add an id or a range"), { target: { value: text } });
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
}

describe("Filters", () => {
  beforeEach(() => {
    vi.mocked(setFilter).mockClear();
    localStorage.clear();
  });

  it("starts off and sends nothing while the panel is edited", () => {
    render(<Filters />);
    addId("100");
    expect(toggle()).toHaveAttribute("aria-checked", "false");
    expect(setFilter).not.toHaveBeenCalled();
  });

  it("hides the listed ids by default", async () => {
    render(<Filters />);
    addId("100");
    fireEvent.click(screen.getByRole("radio", { name: "Extended" }));
    fireEvent.click(toggle());
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));
    expect(sent()).toMatchObject({ ids: "0-FF, 101-1FFFFFFF", format: "extended", channels: [] });
  });

  it("shows only the listed ids in that mode", async () => {
    render(<Filters />);
    addId("100-1FF");
    addId("300");
    fireEvent.click(screen.getByRole("radio", { name: "Show only these" }));
    fireEvent.click(toggle());
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));
    expect(sent()).toMatchObject({ ids: "100-1FF, 300" });
  });

  it("keeps the rules when turned off, and lets every frame through", async () => {
    render(<Filters />);
    addId("100");
    fireEvent.click(toggle());
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));
    fireEvent.click(toggle());
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "false"));
    expect(sent()).toMatchObject({ ids: "", format: "any" });
    expect(screen.getByRole("list", { name: "Listed ids" })).toHaveTextContent("100");
  });

  it("shows changes made while on until they are applied", async () => {
    render(<Filters />);
    fireEvent.click(toggle());
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));
    expect(screen.queryByText("Changes not applied")).not.toBeInTheDocument();

    addId("200");
    expect(screen.getByText("Changes not applied")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Apply changes" }));
    await waitFor(() => expect(screen.queryByText("Changes not applied")).not.toBeInTheDocument());
    expect(sent()).toMatchObject({ ids: "0-1FF, 201-1FFFFFFF" });
  });

  it("flags an invalid id without adding a rule", () => {
    render(<Filters />);
    addId("ZZZ");
    expect(screen.getByRole("alert")).toHaveTextContent("hexadecimal id");
    expect(screen.queryByRole("list", { name: "Listed ids" })).not.toBeInTheDocument();
  });

  it("refuses invalid channels and stays off", async () => {
    render(<Filters />);
    fireEvent.change(screen.getByLabelText("Channels"), { target: { value: "abc" } });
    fireEvent.click(toggle());
    expect(await screen.findByRole("alert")).toHaveTextContent("channels must be numbers");
    expect(setFilter).not.toHaveBeenCalled();
    expect(toggle()).toHaveAttribute("aria-checked", "false");
  });

  it("empties the panel on Reset without touching the backend", () => {
    render(<Filters />);
    addId("100");
    fireEvent.click(screen.getByRole("button", { name: "Reset fields" }));
    expect(screen.queryByRole("list", { name: "Listed ids" })).not.toBeInTheDocument();
    expect(setFilter).not.toHaveBeenCalled();
  });

  it("saves the panel as a profile and applies it again later", async () => {
    const { unmount } = render(<Filters />);
    addId("1A0");
    fireEvent.click(screen.getByRole("button", { name: "Save as new" }));
    fireEvent.change(screen.getByLabelText("Filter name"), {
      target: { value: "No 1A0" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    unmount();

    // A new panel (as after a restart) finds the profile in local storage.
    render(<Filters />);
    expect(screen.queryByRole("list", { name: "Listed ids" })).not.toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Saved filter"), { target: { value: "No 1A0" } });
    expect(await screen.findByRole("list", { name: "Listed ids" })).toHaveTextContent("1A0");
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));
    expect(sent()).toMatchObject({ ids: "0-19F, 1A1-1FFFFFFF" });
  });

  it("applies the changes when they are saved while the filter is on", async () => {
    render(<Filters />);
    addId("1A0");
    fireEvent.click(screen.getByRole("button", { name: "Save as new" }));
    fireEvent.change(screen.getByLabelText("Filter name"), { target: { value: "No 1A0" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(setFilter).not.toHaveBeenCalled();

    fireEvent.click(toggle());
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));
    addId("2B0");
    expect(screen.getByText("Changes not applied")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Save changes" }));
    await waitFor(() => expect(screen.queryByText("Changes not applied")).not.toBeInTheDocument());
    expect(sent()).toMatchObject({ ids: "0-19F, 1A1-2AF, 2B1-1FFFFFFF" });
  });

  it("deletes the selected profile", () => {
    render(<Filters />);
    fireEvent.click(screen.getByRole("button", { name: "Save as new" }));
    fireEvent.change(screen.getByLabelText("Filter name"), {
      target: { value: "Tmp" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(screen.getByRole("option", { name: "Tmp" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Delete saved filter" }));
    expect(screen.queryByRole("option", { name: "Tmp" })).not.toBeInTheDocument();
  });

  it("empties the panel and turns the filter off when no saved filter is picked", async () => {
    render(<Filters />);
    addId("1A0");
    fireEvent.click(screen.getByRole("button", { name: "Save as new" }));
    fireEvent.change(screen.getByLabelText("Filter name"), {
      target: { value: "No 1A0" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    fireEvent.change(screen.getByLabelText("Saved filter"), { target: { value: "No 1A0" } });
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));

    fireEvent.change(screen.getByLabelText("Saved filter"), { target: { value: "" } });
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "false"));
    expect(sent()).toMatchObject({ ids: "" });
    expect(screen.queryByRole("list", { name: "Listed ids" })).not.toBeInTheDocument();
  });

  it("never flags pending changes while a saved filter is being loaded", async () => {
    render(<Filters />);
    addId("1A0");
    fireEvent.click(screen.getByRole("button", { name: "Save as new" }));
    fireEvent.change(screen.getByLabelText("Filter name"), {
      target: { value: "No 1A0" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    fireEvent.change(screen.getByLabelText("Saved filter"), { target: { value: "No 1A0" } });
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "true"));

    // The backend answers later: until then nothing on screen may change.
    let answer = () => {};
    vi.mocked(setFilter).mockImplementationOnce(
      () => new Promise<void>((resolve) => (answer = resolve)),
    );
    fireEvent.change(screen.getByLabelText("Saved filter"), { target: { value: "" } });
    expect(screen.queryByText("Changes not applied")).not.toBeInTheDocument();
    expect(toggle()).toHaveAttribute("aria-checked", "true");

    answer();
    await waitFor(() => expect(toggle()).toHaveAttribute("aria-checked", "false"));
    expect(screen.queryByText("Changes not applied")).not.toBeInTheDocument();
  });
});
