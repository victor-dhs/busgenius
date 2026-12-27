import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { DockviewApi } from "dockview-react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  openDatabases,
  pickDatabases,
  removeDatabase,
  type DatabaseInfo,
  type Databases as Answer,
} from "@/api";

import { DatabaseStatus } from "./database-status";
import { loadPaths, savePaths, STORAGE_KEY } from "./database-storage";
import { Databases } from "./databases";
import { DatabasesContext } from "./databases-context";
import { useDatabases } from "./use-databases";

vi.mock("@/api", () => ({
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

describe("loadPaths", () => {
  it("ignores what it cannot read", () => {
    for (const saved of ["{", "null", '{"version":2,"paths":["a"]}', '{"version":1}']) {
      localStorage.setItem(STORAGE_KEY, saved);
      expect(loadPaths()).toEqual([]);
    }
  });
});
