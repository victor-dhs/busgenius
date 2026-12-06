import { Check, X } from "lucide-react";
import { useState, type FormEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { setFilter, type FilterArgs } from "@/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { parseChannels } from "@/lib/channels";

type Format = "any" | "standard" | "extended";
type Direction = "any" | "rx" | "tx";

const DEFAULTS = {
  ids: "",
  mask: "",
  format: "any" as Format,
  direction: "any" as Direction,
  kinds: { data: true, remote: true, error: true },
  channels: "",
};

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="text-muted-foreground">{label}</span>
      {children}
    </div>
  );
}

/** Side panel filters. They are applied by the Rust backend to both the trace and the fixed view. */
export function Filters() {
  const { t } = useTranslation();
  const [ids, setIds] = useState(DEFAULTS.ids);
  const [mask, setMask] = useState(DEFAULTS.mask);
  const [format, setFormat] = useState<Format>(DEFAULTS.format);
  const [direction, setDirection] = useState<Direction>(DEFAULTS.direction);
  const [kinds, setKinds] = useState(DEFAULTS.kinds);
  const [channels, setChannels] = useState(DEFAULTS.channels);
  const [message, setMessage] = useState("");

  const send = async (args: Omit<FilterArgs, "channels"> & { channels: string }) => {
    const parsed = parseChannels(args.channels);
    if (parsed === null) {
      setMessage(t("filters.invalidChannels"));
      return;
    }
    try {
      await setFilter({ ...args, channels: parsed });
      setMessage("");
    } catch (e) {
      // The previous filter stays active in the backend.
      setMessage(String(e));
    }
  };

  const apply = (e: FormEvent) => {
    e.preventDefault();
    void send({ ids, mask, format, direction, kinds, channels });
  };

  const clear = () => {
    setIds(DEFAULTS.ids);
    setMask(DEFAULTS.mask);
    setFormat(DEFAULTS.format);
    setDirection(DEFAULTS.direction);
    setKinds(DEFAULTS.kinds);
    setChannels(DEFAULTS.channels);
    void send(DEFAULTS);
  };

  const kindOptions = [
    { key: "data", label: t("filters.data") },
    { key: "remote", label: t("filters.remote") },
    { key: "error", label: t("filters.error") },
  ] as const;

  return (
    <form onSubmit={apply} className="flex flex-col gap-3">
      <h2 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
        {t("filters.title")}
      </h2>

      <label className="flex flex-col gap-1">
        <span className="text-muted-foreground">{t("filters.ids")}</span>
        <Input
          value={ids}
          onChange={(e) => setIds(e.target.value)}
          placeholder={t("filters.idsPlaceholder")}
          className="font-mono"
        />
      </label>

      <label className="flex flex-col gap-1">
        <span className="text-muted-foreground">{t("filters.mask")}</span>
        <Input
          value={mask}
          onChange={(e) => setMask(e.target.value)}
          placeholder={t("filters.maskPlaceholder")}
          className="font-mono"
        />
      </label>

      <Field label={t("filters.format")}>
        <Segmented
          label={t("filters.format")}
          value={format}
          onChange={setFormat}
          options={[
            { value: "any", label: t("filters.any") },
            { value: "standard", label: t("filters.standard") },
            { value: "extended", label: t("filters.extended") },
          ]}
        />
      </Field>

      <Field label={t("filters.direction")}>
        <Segmented
          label={t("filters.direction")}
          value={direction}
          onChange={setDirection}
          options={[
            { value: "any", label: t("filters.any") },
            { value: "rx", label: "Rx" },
            { value: "tx", label: "Tx" },
          ]}
        />
      </Field>

      <Field label={t("filters.kinds")}>
        <div className="flex gap-4">
          {kindOptions.map((k) => (
            <label key={k.key} className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={kinds[k.key]}
                onChange={(e) => setKinds({ ...kinds, [k.key]: e.target.checked })}
                className="size-3.5 accent-primary"
              />
              {k.label}
            </label>
          ))}
        </div>
      </Field>

      <label className="flex flex-col gap-1">
        <span className="text-muted-foreground">{t("filters.channels")}</span>
        <Input
          value={channels}
          onChange={(e) => setChannels(e.target.value)}
          placeholder={t("filters.channelsPlaceholder")}
          className="font-mono"
        />
      </label>

      <div className="flex gap-2">
        <Button type="submit" className="flex-1">
          <Check aria-hidden />
          {t("filters.apply")}
        </Button>
        <Button type="button" variant="outline" onClick={clear}>
          <X aria-hidden />
          {t("filters.clear")}
        </Button>
      </div>

      {message && (
        <p role="alert" className="text-destructive">
          {t("filters.failed", { message })}
        </p>
      )}
    </form>
  );
}
