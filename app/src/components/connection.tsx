import { useState } from "react";

import { connect, disconnect, listInterfaces, type Interfaces, type Status } from "../api";
import { effectiveInterface } from "../lib/interface-selection";
import { usePoll } from "../use-poll";

const BITRATES = [125000, 250000, 500000, 1000000];

interface Props {
  state: Status["state"];
  onConnected: () => void;
}

export function Connection({ state, onConnected }: Props) {
  const [list, setList] = useState<Interfaces>({ interfaces: [], message: null });
  const [selected, setSelected] = useState("");
  const [bitrate, setBitrate] = useState(250000);
  const [listenOnly, setListenOnly] = useState(false);
  const [virtualRate, setVirtualRate] = useState("9000");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  // Set after a successful connect until the status poll reports the session.
  const [pending, setPending] = useState(false);

  const hasSession = state !== "disconnected";
  if (pending && hasSession) setPending(false);
  usePoll(listInterfaces, setList, 2000, !hasSession);

  const current = effectiveInterface(selected, list.interfaces);
  const isVirtual = current === "virtual";

  const doConnect = async () => {
    setError("");
    setBusy(true);
    try {
      await connect(current, bitrate, listenOnly, Number(virtualRate) || 0);
      setPending(true);
      onConnected();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const doDisconnect = async () => {
    setError("");
    setBusy(true);
    try {
      await disconnect();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <fieldset>
      <legend>Connection</legend>
      <label>
        Interface{" "}
        <select value={current} onChange={(e) => setSelected(e.target.value)}>
          {list.interfaces.map((i) => (
            <option key={i.name} value={i.name} disabled={!i.available}>
              {i.name} - {i.label}
              {i.available ? "" : " (unavailable)"}
            </option>
          ))}
        </select>
      </label>{" "}
      <label>
        Bitrate{" "}
        <select value={bitrate} onChange={(e) => setBitrate(Number(e.target.value))}>
          {BITRATES.map((b) => (
            <option key={b} value={b}>
              {b}
            </option>
          ))}
        </select>
      </label>{" "}
      <label>
        <input
          type="checkbox"
          checked={listenOnly}
          onChange={(e) => setListenOnly(e.target.checked)}
        />{" "}
        Listen only
      </label>{" "}
      {isVirtual && (
        <label>
          Generator rate (frames/s){" "}
          <input value={virtualRate} onChange={(e) => setVirtualRate(e.target.value)} />
        </label>
      )}{" "}
      <button
        onClick={() => void doConnect()}
        disabled={busy || pending || hasSession || current === ""}
      >
        Connect
      </button>{" "}
      <button onClick={() => void doDisconnect()} disabled={busy || !hasSession}>
        Disconnect
      </button>
      {list.message && <p>{list.message}</p>}
      {error && <p>Error: {error}</p>}
    </fieldset>
  );
}
