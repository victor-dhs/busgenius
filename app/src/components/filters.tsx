import { useState } from "react";

import { setFilter } from "../api";

function parseChannels(text: string): number[] | null {
  const parts = text.split(/[\s,]+/).filter((p) => p !== "");
  const out: number[] = [];
  for (const p of parts) {
    if (!/^\d+$/.test(p) || Number(p) > 255) return null;
    out.push(Number(p));
  }
  return out;
}

export function Filters() {
  const [ids, setIds] = useState("");
  const [mask, setMask] = useState("");
  const [format, setFormat] = useState("any");
  const [direction, setDirection] = useState("any");
  const [data, setData] = useState(true);
  const [remote, setRemote] = useState(true);
  const [error, setError] = useState(true);
  const [channels, setChannels] = useState("");
  const [message, setMessage] = useState("");

  const apply = async () => {
    const parsed = parseChannels(channels);
    if (parsed === null) {
      setMessage("Invalid channels: use decimal numbers separated by commas or spaces");
      return;
    }
    try {
      await setFilter({
        ids,
        mask,
        format,
        channels: parsed,
        direction,
        kinds: { data, remote, error },
      });
      setMessage("");
    } catch (e) {
      setMessage(String(e));
    }
  };

  return (
    <fieldset>
      <legend>Filters</legend>
      <label>
        IDs <input value={ids} onChange={(e) => setIds(e.target.value)} />
      </label>{" "}
      <label>
        Mask <input value={mask} onChange={(e) => setMask(e.target.value)} />
      </label>{" "}
      <label>
        Format{" "}
        <select value={format} onChange={(e) => setFormat(e.target.value)}>
          <option value="any">any</option>
          <option value="standard">standard</option>
          <option value="extended">extended</option>
        </select>
      </label>{" "}
      <label>
        Direction{" "}
        <select value={direction} onChange={(e) => setDirection(e.target.value)}>
          <option value="any">any</option>
          <option value="rx">rx</option>
          <option value="tx">tx</option>
        </select>
      </label>{" "}
      <label>
        <input type="checkbox" checked={data} onChange={(e) => setData(e.target.checked)} /> data
      </label>{" "}
      <label>
        <input type="checkbox" checked={remote} onChange={(e) => setRemote(e.target.checked)} />{" "}
        remote
      </label>{" "}
      <label>
        <input type="checkbox" checked={error} onChange={(e) => setError(e.target.checked)} /> error
      </label>{" "}
      <label>
        Channels <input value={channels} onChange={(e) => setChannels(e.target.value)} />
      </label>{" "}
      <button onClick={() => void apply()}>Apply</button>
      {message && <p>Filter error: {message}</p>}
    </fieldset>
  );
}
