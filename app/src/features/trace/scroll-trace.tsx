import { useRef, useState, type WheelEvent } from "react";

import { traceTail, traceWindow, type TraceWindow } from "@/api";
import { usePoll } from "@/hooks/use-poll";

import { clampStart, followWindow, scrollBy, VISIBLE_ROWS } from "./window-position";

export function ScrollTrace() {
  const [win, setWin] = useState<TraceWindow | null>(null);
  const [paused, setPaused] = useState(false);
  const [start, setStart] = useState(0);
  const [overwritten, setOverwritten] = useState(0);
  const generation = useRef(0);

  usePoll(() => traceTail(VISIBLE_ROWS), setWin, 33, !paused);

  const onWindow = (next: TraceWindow) => {
    setWin(next);
    if (next.filterGeneration !== generation.current) {
      generation.current = next.filterGeneration;
      setStart(clampStart(next.endOrdinal, next.firstOrdinal, next.endOrdinal, VISIBLE_ROWS));
      setOverwritten(0);
      return;
    }
    const followed = followWindow(start, next.firstOrdinal, next.endOrdinal, VISIBLE_ROWS);
    setStart(followed.start);
    if (followed.overwritten > 0) setOverwritten((n) => n + followed.overwritten);
  };
  // The window is refreshed at once when `start` changes, then every 500 ms.
  usePoll(() => traceWindow(start, VISIBLE_ROWS), onWindow, 500, paused, start);

  const pause = () => {
    if (!win) return;
    generation.current = win.filterGeneration;
    setStart(win.startOrdinal);
    setOverwritten(0);
    setPaused(true);
  };

  const first = win?.firstOrdinal ?? 0;
  const end = win?.endOrdinal ?? 0;
  const max = Math.max(first, end - VISIBLE_ROWS);

  const onWheel = (e: WheelEvent) => {
    if (!paused) return;
    const delta = e.deltaY > 0 ? 3 : -3;
    setStart((s) => scrollBy(s, delta, first, end, VISIBLE_ROWS));
  };

  return (
    <section onWheel={onWheel}>
      <h2>Trace</h2>
      {paused ? (
        <button
          onClick={() => {
            setPaused(false);
            setOverwritten(0);
          }}
        >
          Resume
        </button>
      ) : (
        <button onClick={pause}>Pause</button>
      )}
      {paused && (
        <>
          {" "}
          <input
            type="range"
            min={first}
            max={max}
            value={clampStart(start, first, end, VISIBLE_ROWS)}
            onChange={(e) => setStart(Number(e.target.value))}
          />{" "}
          {start} / {max}
          {overwritten > 0 && ` - ${overwritten} frames overwritten`}
        </>
      )}
      <table>
        <thead>
          <tr>
            <th>#</th>
            <th>time</th>
            <th>interface</th>
            <th>id</th>
            <th>kind</th>
            <th>dlc</th>
            <th>data</th>
            <th>dir</th>
          </tr>
        </thead>
        <tbody>
          {win?.rows.map((r) => (
            <tr key={r.ordinal}>
              <td>{r.ordinal}</td>
              <td>{r.time}</td>
              <td>{r.interface}</td>
              <td>{r.id}</td>
              <td>{r.kind}</td>
              <td>{r.dlc}</td>
              <td>{r.data}</td>
              <td>{r.direction}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
