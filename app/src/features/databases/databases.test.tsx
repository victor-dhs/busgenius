import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { DockviewApi } from "dockview-react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  findMessages,
  messageDetails,
  openDatabases,
  pickDatabases,
  removeDatabase,
  type DatabaseInfo,
  type Databases as Answer,
  type FoundMessage,
  type SignalInfo,
} from "@/api";

import { DatabaseStatus } from "./database-status";
import { loadPaths, savePaths, STORAGE_KEY } from "./database-storage";
import { Databases } from "./databases";
import { DatabasesContext } from "./databases-context";
import { useDatabases } from "./use-databases";

vi.mock("@/api", () => ({
  findMessages: vi.fn(),
  messageDetails: vi.fn(),
  openDatabases: vi.fn(),
  pickDatabases: vi.fn(),
  removeDatabase: vi.fn(),
}));

const info = (name: string, other: Partial<DatabaseInfo> = {}): DatabaseInfo => ({
  path: `C:\\dbc\\${name}`,
  name,
  error: null,
  messages: 2,
  signals: 1,
  warnings: [],
  ...other,
});
const answer = (...databases: DatabaseInfo[]): Answer => ({ databases, conflicts: [] });

const addPanel = vi.fn();
const workspace = { getPanel: () => undefined, addPanel } as unknown as DockviewApi;

/** The panel and the top bar button, on the same state as in the app. */
function Harness() {
  const databases = useDatabases();
  return (
    <DatabasesContext value={databases}>
      <DatabaseStatus databases={databases} workspace={workspace} />
      <Databases />
    </DatabasesContext>
  );
}

const addButton = () => screen.getByRole("button", { name: "Add DBC files" });
const ready = () => waitFor(() => expect(addButton()).toBeEnabled());

beforeEach(() => {
  localStorage.clear();
  vi.resetAllMocks();
  vi.mocked(openDatabases).mockResolvedValue(answer());
  vi.mocked(findMessages).mockResolvedValue({ total: 0, messages: [] });
});

describe("Databases", () => {
  it("opens the files of the last session again", async () => {
    savePaths(["C:\\dbc\\a.dbc"]);
    vi.mocked(openDatabases).mockResolvedValue(answer(info("a.dbc")));
    render(<Harness />);
    expect(await screen.findByText("a.dbc")).toBeInTheDocument();
    expect(screen.getByText("2 messages, 1 signal")).toBeInTheDocument();
    expect(openDatabases).toHaveBeenCalledWith(["C:\\dbc\\a.dbc"]);
  });

  it("adds the chosen files and remembers them", async () => {
    render(<Harness />);
    expect(await screen.findByText("No DBC file loaded")).toBeInTheDocument();
    vi.mocked(pickDatabases).mockResolvedValue(["C:\\dbc\\b.dbc"]);
    vi.mocked(openDatabases).mockResolvedValue(answer(info("b.dbc")));
    fireEvent.click(addButton());
    expect(await screen.findByText("b.dbc")).toBeInTheDocument();
    expect(loadPaths()).toEqual(["C:\\dbc\\b.dbc"]);
  });

  it("changes nothing when the choice is cancelled", async () => {
    render(<Harness />);
    await ready();
    vi.mocked(pickDatabases).mockResolvedValue([]);
    fireEvent.click(addButton());
    await ready();
    expect(openDatabases).toHaveBeenCalledTimes(1);
  });

  it("reads a file again and removes it", async () => {
    vi.mocked(openDatabases).mockResolvedValue(answer(info("a.dbc")));
    render(<Harness />);
    await screen.findByText("a.dbc");
    fireEvent.click(screen.getByRole("button", { name: "Read a.dbc again" }));
    await ready();
    expect(openDatabases).toHaveBeenLastCalledWith(["C:\\dbc\\a.dbc"]);

    vi.mocked(removeDatabase).mockResolvedValue(answer());
    fireEvent.click(screen.getByRole("button", { name: "Remove a.dbc" }));
    expect(await screen.findByText("No DBC file loaded")).toBeInTheDocument();
    expect(loadPaths()).toEqual([]);
  });

  it("shows the problems of a file and the conflicts, also in the top bar", async () => {
    vi.mocked(openDatabases).mockResolvedValue({
      ...answer(info("a.dbc", { warnings: ["line 4: Speed: not readable, ignored"] })),
      conflicts: [{ id: "100", used: "Mine", usedFile: "a.dbc", hidden: "Yours", hiddenFile: "b" }],
    });
    render(<Harness />);
    expect(await screen.findByText("line 4: Speed: not readable, ignored")).toBeInTheDocument();
    expect(screen.getByText("1 problem in this file. The rest is loaded.")).toBeInTheDocument();
    expect(screen.getByText("100: Mine (a.dbc) is used, not Yours (b)")).toBeInTheDocument();
    expect(screen.getByLabelText("Some DBC files have problems")).toBeInTheDocument();
  });

  it("keeps a file that cannot be loaded, with the reason", async () => {
    vi.mocked(openDatabases).mockResolvedValue(answer(info("a.dbc", { error: "not a DBC file" })));
    render(<Harness />);
    expect(await screen.findByRole("alert")).toHaveTextContent("Not loaded: not a DBC file");
    expect(screen.getByLabelText("Some DBC files are not loaded")).toBeInTheDocument();
    expect(loadPaths()).toEqual(["C:\\dbc\\a.dbc"]);
  });

  it("keeps the saved files when the backend does not answer", async () => {
    savePaths(["C:\\dbc\\a.dbc"]);
    vi.mocked(openDatabases).mockRejectedValue("no backend");
    render(<Harness />);
    expect(await screen.findByText("no backend")).toBeInTheDocument();
    expect(loadPaths()).toEqual(["C:\\dbc\\a.dbc"]);
  });

  it("opens the panel from the top bar", async () => {
    render(<Harness />);
    await ready();
    fireEvent.click(screen.getByRole("button", { name: "DBC" }));
    expect(addPanel).toHaveBeenCalledWith(expect.objectContaining({ id: "databases" }));
  });
});

const found = (index: number, name: string, other: Partial<FoundMessage> = {}): FoundMessage => ({
  path: "C:\\dbc\\a.dbc",
  index,
  id: "100",
  name,
  length: 8,
  signals: 2,
  matches: [],
  ...other,
});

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

describe("Messages", () => {
  beforeEach(() => vi.mocked(openDatabases).mockResolvedValue(answer(info("a.dbc"))));

  it("searches as the user types and tells which signals were found", async () => {
    vi.mocked(findMessages).mockResolvedValue({ total: 1, messages: [found(0, "Engine")] });
    render(<Harness />);
    expect(await screen.findByText("Engine")).toBeInTheDocument();
    vi.mocked(findMessages).mockResolvedValue({
      total: 1,
      messages: [found(3, "Gearbox", { matches: ["OutputSpeed"] })],
    });
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "speed" } });
    expect(await screen.findByText("Signals found: OutputSpeed")).toBeInTheDocument();
    expect(findMessages).toHaveBeenLastCalledWith("speed", 200);

    vi.mocked(findMessages).mockResolvedValue({ total: 0, messages: [] });
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "zzz" } });
    expect(await screen.findByText(/No message or signal matches/)).toBeInTheDocument();
  });

  it("unfolds a message, then a signal, and shows one multiplexed page at a time", async () => {
    const page = (value: number): SignalInfo["multiplexed"] => ({
      multiplexor: 0,
      values: [[value, value]],
    });
    vi.mocked(findMessages).mockResolvedValue({ total: 1, messages: [found(2, "Diagnostic")] });
    vi.mocked(messageDetails).mockResolvedValue({
      comment: "Sent on request",
      transmitter: "Engine",
      cycleTimeMs: 100,
      j1939: false,
      signals: [
        signal("Page", { labels: [{ raw: "0", text: "Oil" }] }),
        signal("Pressure", { multiplexed: page(0), unit: "bar", factor: 0.01, offset: -4 }),
        // Physical, with texts for its special values only.
        signal("Speed", { unit: "rpm", labels: [{ raw: "255", text: "Not available" }] }),
        signal("Level", { multiplexed: page(0), range: [0, 100] }),
        signal("Fuel", { multiplexed: page(1), decodable: false }),
      ],
    });
    render(<Harness />);
    fireEvent.click(await screen.findByRole("button", { name: /Diagnostic/ }));
    expect(await screen.findByText("8 bytes · Sent by Engine · every 100 ms")).toBeInTheDocument();
    expect(messageDetails).toHaveBeenCalledWith("C:\\dbc\\a.dbc", 2);
    expect(screen.getByText("Sent on request")).toBeInTheDocument();
    expect(screen.getByText("0 to 100")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Details of Fuel" })).not.toBeInTheDocument();

    expect(screen.getByRole("button", { name: /^Speed/ })).toHaveTextContent("Speedrpm1 value");

    // Named values wait for a click on the signal, the technical details for one on its button.
    expect(screen.queryByText("Oil")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /^Page/ }));
    expect(screen.getByText("Oil")).toBeInTheDocument();
    expect(screen.queryByText("Intel, unsigned")).not.toBeInTheDocument();
    const details = screen.getByRole("button", { name: "Details of Pressure" });
    fireEvent.click(details);
    expect(screen.getByText("Intel, unsigned")).toBeInTheDocument();
    expect(screen.getByText("raw × 0.01 - 4")).toBeInTheDocument();
    expect(screen.getByText("Page = 0")).toBeInTheDocument();
    act(() => details.blur());
    expect(screen.queryByText("Intel, unsigned")).not.toBeInTheDocument();

    expect(screen.getByRole("button", { name: "0 Oil" })).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByRole("button", { name: "1" }));
    expect(screen.getByRole("button", { name: "Details of Fuel" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Details of Pressure" })).not.toBeInTheDocument();
    expect(screen.getByText(/no value will be shown/)).toBeInTheDocument();
  });

  it("lists a big file by parts", async () => {
    vi.mocked(findMessages).mockResolvedValue({ total: 500, messages: [found(0, "Engine")] });
    render(<Harness />);
    expect(await screen.findByText("1 of 500 messages")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Show more" }));
    await waitFor(() => expect(findMessages).toHaveBeenLastCalledWith("", 400));
  });
});

describe("loadPaths", () => {
  it("ignores what it cannot read", () => {
    for (const saved of ["{", "null", '{"version":2,"paths":["a"]}', '{"version":1}']) {
      localStorage.setItem(STORAGE_KEY, saved);
      expect(loadPaths()).toEqual([]);
    }
  });
});
