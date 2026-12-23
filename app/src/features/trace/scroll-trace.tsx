import { Pause, Play } from "lucide-react";
import { useEffect, useRef, useState, type WheelEvent } from "react";
import { useTranslation } from "react-i18next";

import { traceTail, traceWindow, type Row, type TraceWindow } from "@/api";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ColumnPicker } from "@/components/ui/column-picker";
import { useLatestRequest } from "@/hooks/use-latest-request";
import { usePoll } from "@/hooks/use-poll";
import { useStoredColumns } from "@/hooks/use-stored-columns";
import { formatCount } from "@/lib/format";
import { cn } from "@/lib/utils";

import { rowClass } from "./row-style";
import {
  clampStart,
  DEFAULT_ROWS,
  followWindow,
  ROW_HEIGHT,
  rowsForHeight,
  scrollBy,
  wheelRows,
} from "./window-position";

const COLUMNS = ["ordinal", "time", "channel", "direction", "id", "kind", "dlc", "data"] as const;
type Column = (typeof COLUMNS)[number];

const RIGHT_ALIGNED: Column[] = ["ordinal", "time", "dlc"];

/** What each column shows of a row, and how. */
const CELLS: Record<Column, (row: Row) => { text: string | number; className?: string }> = {
  ordinal: (r) => ({ text: r.ordinal, className: "text-muted-foreground" }),
  time: (r) => ({ text: r.time }),
  channel: (r) => ({ text: r.interface, className: "text-muted-foreground" }),
  direction: (r) => ({ text: r.direction, className: r.direction === "Tx" ? "text-primary" : "" }),
  id: (r) => ({ text: r.id, className: "font-semibold" }),
  kind: (r) => ({ text: r.kind }),
  dlc: (r) => ({ text: r.dlc }),
  data: (r) => ({ text: r.data, className: "tracking-wide" }),
};

/** Number of rows that fit in the element, followed as it is resized. */
function useFittingRows() {
  const ref = useRef<HTMLDivElement>(null);
  const [rows, setRows] = useState(DEFAULT_ROWS);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) =>
      setRows(rowsForHeight(entry.contentRect.height)),
    );
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return { ref, rows };
}

export function ScrollTrace() {
  const { t } = useTranslation();
  const { ref, rows: visible } = useFittingRows();
  const [columns, toggleColumn] = useStoredColumns("busgenius.traceColumns", COLUMNS);
  // Every column but the widest one is as narrow as its content; that one takes the rest.
  const fill = columns.includes("data") ? "data" : columns[columns.length - 1];
  const [win, setWin] = useState<TraceWindow | null>(null);
  const [paused, setPaused] = useState(false);
  const [start, setStart] = useState(0);
  const [overwritten, setOverwritten] = useState(0);
  const generation = useRef(0);
  const wheelRest = useRef(0);

  usePoll(() => traceTail(visible), setWin, 33, !paused);

  const onWindow = (next: TraceWindow) => {
    setWin(next);
    if (next.filterGeneration !== generation.current) {
      generation.current = next.filterGeneration;
      setStart(clampStart(next.endOrdinal, next.firstOrdinal, next.endOrdinal, visible));
      setOverwritten(0);
      return;
    }
    const followed = followWindow(start, next.firstOrdinal, next.endOrdinal, visible);
    setStart(followed.start);
    if (followed.overwritten > 0) setOverwritten((n) => n + followed.overwritten);
  };
  // While paused, the window follows `start` and the height (one request at a time, so that a
  // fast scroll does not queue requests) and is refreshed every 500 ms.
  useLatestRequest(`${start}/${visible}`, () => traceWindow(start, visible), onWindow, paused);
  usePoll(() => traceWindow(start, visible), onWindow, 500, paused);

  const pause = () => {
    if (!win) return;
    generation.current = win.filterGeneration;
    setStart(win.startOrdinal);
    setOverwritten(0);
    setPaused(true);
  };

  const resume = () => {
    setPaused(false);
    setOverwritten(0);
  };

  const first = win?.firstOrdinal ?? 0;
  const end = win?.endOrdinal ?? 0;
  const max = Math.max(first, end - visible);
  const position = clampStart(start, first, end, visible);
  const positionLabel = (value: number) =>
    t("trace.positionValue", { start: formatCount(value), max: formatCount(max) });

  // Scrolling up pauses on the frames shown; scrolling down past the last frame goes live again.
  const onWheel = (e: WheelEvent) => {
    if (!win) return;
    const { rows, rest } = wheelRows(wheelRest.current, e.deltaY, e.deltaMode);
    wheelRest.current = rest;
    if (rows === 0) return;
    if (!paused) {
      if (rows > 0) return;
      pause();
      setStart(scrollBy(win.startOrdinal, rows, first, end, visible));
      return;
    }
    if (rows > 0 && position >= max) {
      wheelRest.current = 0;
      resume();
      return;
    }
    setStart(scrollBy(position, rows, first, end, visible));
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-9 shrink-0 items-center gap-3 border-b px-3">
        {paused ? (
          <Badge tone="warn" dot>
            {t("trace.paused")}
          </Badge>
        ) : (
          <Badge tone="ok" dot>
            {t("trace.live")}
          </Badge>
        )}
        {paused ? (
          <Button variant="outline" size="sm" onClick={resume}>
            <Play aria-hidden />
            {t("trace.resume")}
          </Button>
        ) : (
          <Button variant="outline" size="sm" onClick={pause} disabled={!win}>
            <Pause aria-hidden />
            {t("trace.pause")}
          </Button>
        )}
        {paused && (
          <>
            <input
              type="range"
              aria-label={t("trace.position")}
              min={first}
              max={max}
              value={position}
              onChange={(e) => setStart(Number(e.target.value))}
              className="min-w-0 flex-1 accent-primary"
            />
            {/* As wide as its longest value, so that the slider does not move while scrolling. */}
            <span
              className="whitespace-nowrap text-right font-mono text-muted-foreground"
              style={{ minWidth: `${positionLabel(max).length}ch` }}
            >
              {positionLabel(position)}
            </span>
            {overwritten > 0 && (
              <span className="whitespace-nowrap text-warn">
                {t("trace.overwritten", {
                  count: overwritten,
                  formatted: formatCount(overwritten),
                })}
              </span>
            )}
          </>
        )}
        <ColumnPicker
          className="ml-auto"
          columns={COLUMNS.map((c) => ({
            key: c,
            label: c === "ordinal" ? t("trace.ordinalName") : t(`trace.columns.${c}`),
          }))}
          visible={columns}
          onToggle={toggleColumn}
        />
      </div>

      <div ref={ref} onWheel={onWheel} className="min-h-0 flex-1 overflow-hidden">
        <table className="w-full border-collapse font-mono text-xs">
          <thead className="bg-panel text-left text-muted-foreground">
            <tr style={{ height: ROW_HEIGHT }} className="border-b">
              {columns.map((c) => (
                <th
                  key={c}
                  className={cn(
                    "px-3 font-medium",
                    c !== fill && "w-px",
                    RIGHT_ALIGNED.includes(c) && "text-right",
                  )}
                >
                  {t(`trace.columns.${c}`)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="tabular">
            {win?.rows.map((r) => (
              <TraceRow key={r.ordinal} row={r} columns={columns} />
            ))}
          </tbody>
        </table>
        {win !== null && win.rows.length === 0 && (
          <p className="p-3 text-center text-muted-foreground">{t("trace.empty")}</p>
        )}
      </div>
    </div>
  );
}

function TraceRow({ row, columns }: { row: Row; columns: Column[] }) {
  return (
    <tr
      style={{ height: ROW_HEIGHT }}
      // Striped by ordinal, so that a row keeps its shade while the trace scrolls.
      className={rowClass(row.kind, row.ordinal)}
    >
      {columns.map((c) => {
        const cell = CELLS[c](row);
        return (
          <td
            key={c}
            className={cn("px-3", RIGHT_ALIGNED.includes(c) && "text-right", cell.className)}
          >
            {cell.text}
          </td>
        );
      })}
    </tr>
  );
}
