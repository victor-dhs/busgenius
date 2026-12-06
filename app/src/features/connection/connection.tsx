import { Plug, Unplug } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { connect, disconnect, listInterfaces, type Interfaces, type Status } from "@/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect } from "@/components/ui/native-select";
import { usePoll } from "@/hooks/use-poll";
import { formatBitrate } from "@/lib/format";

import { effectiveInterface } from "./interface-selection";

const BITRATES = [125000, 250000, 500000, 1000000];

interface Props {
  state: Status["state"];
  onConnected: () => void;
}

/** Top bar controls: interface, bit rate, listen-only and connect / disconnect. */
export function Connection({ state, onConnected }: Props) {
  const { t } = useTranslation();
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
  // Settings apply at connect time: they are locked while a session is open.
  const locked = hasSession || busy || pending;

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

  const notice = error ? t("connection.error", { message: error }) : list.message;

  return (
    <div className="flex flex-wrap items-center gap-3">
      <label className="flex items-center gap-1.5 text-muted-foreground">
        {t("connection.interface")}
        <NativeSelect
          value={current}
          onChange={(e) => setSelected(e.target.value)}
          disabled={locked}
          className="max-w-64 text-foreground"
        >
          {list.interfaces.map((i) => (
            <option key={i.name} value={i.name} disabled={!i.available}>
              {i.name} · {i.label}
              {i.available ? "" : ` ${t("connection.unavailable")}`}
            </option>
          ))}
        </NativeSelect>
      </label>

      <label className="flex items-center gap-1.5 text-muted-foreground">
        {t("connection.bitrate")}
        <NativeSelect
          value={bitrate}
          onChange={(e) => setBitrate(Number(e.target.value))}
          disabled={locked}
          className="text-foreground"
        >
          {BITRATES.map((b) => (
            <option key={b} value={b}>
              {formatBitrate(b)}
            </option>
          ))}
        </NativeSelect>
      </label>

      <label className="flex items-center gap-1.5 text-muted-foreground">
        <input
          type="checkbox"
          checked={listenOnly}
          onChange={(e) => setListenOnly(e.target.checked)}
          disabled={locked}
          className="size-3.5 accent-primary"
        />
        {t("connection.listenOnly")}
      </label>

      {isVirtual && (
        <label className="flex items-center gap-1.5 text-muted-foreground">
          {t("connection.generator")}
          <Input
            value={virtualRate}
            onChange={(e) => setVirtualRate(e.target.value)}
            disabled={locked}
            inputMode="numeric"
            className="w-20 font-mono text-foreground"
          />
        </label>
      )}

      {hasSession ? (
        <Button variant="outline" onClick={() => void doDisconnect()} disabled={busy}>
          <Unplug aria-hidden />
          {t("connection.disconnect")}
        </Button>
      ) : (
        <Button onClick={() => void doConnect()} disabled={busy || pending || current === ""}>
          <Plug aria-hidden />
          {t("connection.connect")}
        </Button>
      )}

      {notice && (
        <span
          role={error ? "alert" : undefined}
          title={notice}
          className={`max-w-80 truncate ${error ? "text-destructive" : "text-warn"}`}
        >
          {notice}
        </span>
      )}
    </div>
  );
}
