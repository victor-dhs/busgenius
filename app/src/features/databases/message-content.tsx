import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { messageDetails, type DatabaseInfo, type FoundMessage, type MessageDetails } from "@/api";
import { NativeSelect } from "@/components/ui/native-select";
import { useLatestRequest } from "@/hooks/use-latest-request";
import { cn } from "@/lib/utils";

import { BitMap } from "./bit-map";
import { defaultPages, isPresent, pageChoices, signalColor, type Pages } from "./message-layout";
import { SignalRow } from "./signal-row";

/** Beyond this many pages, a list replaces the buttons. */
const MAX_BUTTONS = 8;

interface Props {
  message: FoundMessage;
  /** Changes when files are read again: the details are then asked again. */
  databases: DatabaseInfo[];
}

/** What an unfolded message shows: its description, the place of its signals, then their list. */
export function MessageContent({ message, databases }: Props) {
  const { t } = useTranslation();
  const [details, setDetails] = useState<MessageDetails | null>(null);
  const [chosen, setChosen] = useState<Pages>({});
  const [active, setActive] = useState<number | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const { path, index } = message;
  const request = useMemo(() => ({ path, index, databases }), [path, index, databases]);
  useLatestRequest(request, (r) => messageDetails(r.path, r.index), setDetails);
  if (!details) return null;

  const facts = [
    t("databases.bytes", { formatted: message.length }),
    details.transmitter && t("databases.sentBy", { name: details.transmitter }),
    details.cycleTimeMs !== null && t("databases.every", { ms: details.cycleTimeMs }),
    details.j1939 && t("databases.j1939"),
  ];
  const { signals } = details;
  const pages = { ...defaultPages(signals, message.matches), ...chosen };
  const shown = signals.flatMap((s, i) => (isPresent(signals, s, pages) ? [i] : []));
  const toggle = (i: number) => setOpen(open === i ? null : i);

  return (
    <div className="flex flex-col gap-2.5 border-t p-2.5">
      <div>
        <p className="text-muted-foreground">{facts.filter(Boolean).join(" · ")}</p>
        {details.comment && <p className="whitespace-pre-line">{details.comment}</p>}
      </div>

      {pageChoices(signals, message.matches)
        .filter(({ multiplexor }) => shown.includes(multiplexor))
        .map(({ multiplexor, options }) => {
          const { name } = signals[multiplexor];
          const choose = (value: number) => setChosen({ ...chosen, [multiplexor]: value });
          return (
            <div
              key={multiplexor}
              role="group"
              aria-label={name}
              className="flex flex-wrap items-center gap-1"
            >
              <span className="mr-1 text-muted-foreground">{name} =</span>
              {options.length > MAX_BUTTONS ? (
                <NativeSelect
                  aria-label={name}
                  value={pages[multiplexor]}
                  onChange={(e) => choose(Number(e.target.value))}
                >
                  {options.map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label}
                      {o.found && " •"}
                    </option>
                  ))}
                </NativeSelect>
              ) : (
                options.map((o) => (
                  <button
                    key={o.value}
                    type="button"
                    aria-pressed={pages[multiplexor] === o.value}
                    onClick={() => choose(o.value)}
                    className={cn(
                      "rounded border px-2 py-0.5 text-muted-foreground hover:bg-secondary",
                      pages[multiplexor] === o.value &&
                        "border-primary bg-secondary text-foreground",
                    )}
                  >
                    {o.label}
                    {o.found && <span className="text-primary"> •</span>}
                  </button>
                ))
              )}
            </div>
          );
        })}

      <BitMap
        length={message.length}
        signals={signals}
        shown={shown}
        active={active}
        onActive={setActive}
        onPick={toggle}
      />

      {signals.length === 0 && <p className="text-muted-foreground">{t("databases.noSignals")}</p>}
      <ul className="flex flex-col">
        {shown.map((i) => (
          <SignalRow
            key={i}
            signal={signals[i]}
            color={signalColor(i)}
            multiplexor={signals[signals[i].multiplexed?.multiplexor ?? -1]?.name ?? null}
            found={message.matches.includes(signals[i].name)}
            faded={active !== null && active !== i}
            open={open === i}
            onToggle={() => toggle(i)}
            onActive={(on) => setActive(on ? i : null)}
          />
        ))}
      </ul>
    </div>
  );
}
