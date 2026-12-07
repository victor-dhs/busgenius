import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { fixedView, type FixedEntry } from "@/api";
import { ColumnPicker } from "@/components/ui/column-picker";
import { Switch } from "@/components/ui/switch";
import { usePoll } from "@/hooks/use-poll";
import { useStoredColumns } from "@/hooks/use-stored-columns";
import { useStoredFlag } from "@/hooks/use-stored-flag";
import { formatCount } from "@/lib/format";
import { cn } from "@/lib/utils";

import {
  entryKey,
  formatAge,
  isHighlighted,
  latestTime,
  track,
  type Activity,
} from "./fixed-activity";
import { rowClass } from "./row-style";
import { visibleRange } from "./virtual-rows";
import { ROW_HEIGHT } from "./window-position";

const COLUMNS = ["channel", "id", "kind", "dlc", "data", "period", "count", "age", "time"] as const;
type Column = (typeof COLUMNS)[number];

const RIGHT_ALIGNED: Column[] = ["dlc", "period", "count", "age", "time"];

/** The absolute time is mostly useful to find a frame in the trace. */
const HIDDEN_BY_DEFAULT: Column[] = ["time"];

interface CellContext {
  /** Draws the payload. */
  bytes: () => ReactNode;
  /** Timestamp of the most recent frame of the bus, in seconds. */
  latest: number;
}

/** What each column shows of an entry, and how. */
const CELLS: Record<
  Column,
  (e: FixedEntry, context: CellContext) => { text: ReactNode; className?: string }
> = {
  channel: (e) => ({ text: e.interface, className: "text-muted-foreground" }),
  id: (e) => ({ text: e.id, className: "font-semibold" }),
  kind: (e) => ({ text: e.kind }),
  dlc: (e) => ({ text: e.dlc }),
  data: (_, { bytes }) => ({ text: bytes(), className: "tracking-wide" }),
  period: (e) => ({ text: e.periodMs === null ? "" : e.periodMs.toFixed(1) }),
  count: (e) => ({ text: formatCount(e.count), className: "text-muted-foreground" }),
  age: (e, { latest }) => ({ text: formatAge(e.time, latest) }),
  time: (e) => ({ text: e.time, className: "text-muted-foreground" }),
};

/** The payload, with the bytes that just changed highlighted. */
function Bytes({
  data,
  activity,
  now,
  highlight,
}: {
  data: string;
  activity?: Activity;
  now: number;
  highlight: boolean;
}) {
  if (data === "") return null;
  return data.split(" ").map((byte, i) => (
    <span
      key={i}
      className={cn(
        "rounded-sm px-px",
        i > 0 && "ml-1",
        highlight && isHighlighted(activity, i, now) && "bg-warn/25 text-warn",
      )}
    >
      {byte}
    </span>
  ));
}

/** Scroll position and height of a scrolling element, followed as it changes. */
function useViewport() {
  const ref = useRef<HTMLDivElement>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [height, setHeight] = useState(0);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => setHeight(entry.contentRect.height));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  // At most one update per frame, however many scroll events the touchpad sends.
  const frame = useRef(0);
  const onScroll = () => {
    if (frame.current) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = 0;
      setScrollTop(ref.current?.scrollTop ?? 0);
    });
  };
  useEffect(() => () => cancelAnimationFrame(frame.current), []);
  return { ref, scrollTop, height, onScroll };
}

/**
 * One line per id with its last frame, period and count. On request, bytes that change are
 * highlighted for a second. Only the rows in view are drawn.
 */
export function FixedTrace() {
  const { t } = useTranslation();
  // The last snapshot, what is remembered of each id and when the snapshot was taken.
  const [{ entries, activity, now }, setView] = useState({
    entries: [] as FixedEntry[],
    activity: new Map<string, Activity>(),
    now: 0,
  });
  const [columns, toggleColumn] = useStoredColumns(
    "busgenius.fixedColumns",
    COLUMNS,
    HIDDEN_BY_DEFAULT,
  );
  const [highlight, setHighlight] = useStoredFlag("busgenius.highlightChanges", false);
  const { ref, scrollTop, height, onScroll } = useViewport();
  usePoll(
    fixedView,
    (next) => {
      const at = performance.now();
      setView((view) => ({ entries: next, activity: track(view.activity, next, at), now: at }));
    },
    100,
  );

  const latest = latestTime(entries);
  const fill = columns.includes("data") ? "data" : columns[columns.length - 1];
  // Until the height is known (and in tests), draw a screenful.
  const { start, end } = visibleRange(scrollTop, height || 800, entries.length, ROW_HEIGHT);

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-9 shrink-0 items-center gap-3 border-b px-3">
        <span className="text-muted-foreground">
          {t("fixed.ids", { count: entries.length, formatted: formatCount(entries.length) })}
        </span>
        <label className="ml-auto flex items-center gap-2 text-muted-foreground">
          {t("fixed.highlight")}
          <Switch checked={highlight} onCheckedChange={setHighlight} />
        </label>
        <ColumnPicker
          columns={COLUMNS.map((c) => ({ key: c, label: t(`fixed.columns.${c}`) }))}
          visible={columns}
          onToggle={toggleColumn}
        />
      </div>

      <div ref={ref} onScroll={onScroll} className="min-h-0 flex-1 overflow-auto">
        <table className="w-full border-collapse font-mono text-xs">
          <thead className="sticky top-0 z-10 bg-panel text-left text-muted-foreground">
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
                  {t(`fixed.columns.${c}`)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody className="tabular">
            {start > 0 && <tr aria-hidden style={{ height: start * ROW_HEIGHT }} />}
            {entries.slice(start, end).map((e, i) => {
              const key = entryKey(e);
              const seen = activity.get(key);
              const bytes = () => (
                <Bytes data={e.data} activity={seen} now={now} highlight={highlight} />
              );
              return (
                <tr
                  key={key}
                  style={{ height: ROW_HEIGHT }}
                  className={rowClass(e.kind, start + i)}
                >
                  {columns.map((c) => {
                    const cell = CELLS[c](e, { bytes, latest });
                    return (
                      <td
                        key={c}
                        className={cn(
                          "px-3",
                          RIGHT_ALIGNED.includes(c) && "text-right",
                          cell.className,
                        )}
                      >
                        {cell.text}
                      </td>
                    );
                  })}
                </tr>
              );
            })}
            {end < entries.length && (
              <tr aria-hidden style={{ height: (entries.length - end) * ROW_HEIGHT }} />
            )}
          </tbody>
        </table>
        {entries.length === 0 && (
          <p className="p-3 text-center text-muted-foreground">{t("fixed.empty")}</p>
        )}
      </div>
    </div>
  );
}
