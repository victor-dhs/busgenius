import { useState } from "react";

import { fixedView, type FixedEntry } from "@/api";
import { usePoll } from "@/hooks/use-poll";

export function FixedTrace() {
  const [entries, setEntries] = useState<FixedEntry[]>([]);
  usePoll(fixedView, setEntries, 100);

  return (
    <section>
      <h2>Fixed trace</h2>
      <table>
        <thead>
          <tr>
            <th>interface</th>
            <th>id</th>
            <th>kind</th>
            <th>dlc</th>
            <th>data</th>
            <th>count</th>
            <th>period ms</th>
            <th>time</th>
          </tr>
        </thead>
        <tbody>
          {entries.map((e) => (
            <tr key={`${e.interface}/${e.id}/${e.kind}`}>
              <td>{e.interface}</td>
              <td>{e.id}</td>
              <td>{e.kind}</td>
              <td>{e.dlc}</td>
              <td>{e.data}</td>
              <td>{e.count}</td>
              <td>{e.periodMs === null ? "" : e.periodMs.toFixed(1)}</td>
              <td>{e.time}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
