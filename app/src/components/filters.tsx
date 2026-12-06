import { Check, RotateCcw } from "lucide-react";
import { useState, type FormEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { setFilter } from "@/api";
import { FilterProfiles } from "@/components/filter-profiles";
import { FilterRules } from "@/components/filter-rules";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { Switch } from "@/components/ui/switch";
import { parseChannels } from "@/lib/channels";
import { DEFAULT_DRAFT as DEFAULTS, draftKey, type FilterDraft } from "@/lib/filter-draft";
import { rulesToIdList, type IdMode } from "@/lib/id-rules";

type Format = FilterDraft["format"];
type Direction = FilterDraft["direction"];

const DEFAULTS_KEY = draftKey(DEFAULTS);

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
  const [idMode, setIdMode] = useState<IdMode>(DEFAULTS.idMode);
  const [rules, setRules] = useState(DEFAULTS.rules);
  const [mask, setMask] = useState(DEFAULTS.mask);
  const [format, setFormat] = useState<Format>(DEFAULTS.format);
  const [direction, setDirection] = useState<Direction>(DEFAULTS.direction);
  const [kinds, setKinds] = useState(DEFAULTS.kinds);
  const [channels, setChannels] = useState(DEFAULTS.channels);
  const [message, setMessage] = useState("");
  // Whether the backend filters with the panel (it starts without a filter), and with which state.
  const [enabled, setEnabled] = useState(false);
  const [applied, setApplied] = useState(DEFAULTS_KEY);

  const draft: FilterDraft = { idMode, rules, mask, format, direction, kinds, channels };
  const pending = enabled && draftKey(draft) !== applied;

  /** Sends `next` to the backend; returns whether it is now the active filter. */
  const send = async (next: FilterDraft): Promise<boolean> => {
    const { idMode, rules, channels, ...rest } = next;
    const ids = rulesToIdList(rules, idMode);
    if (ids === null) {
      setMessage(t("filters.everythingHidden"));
      return false;
    }
    const parsed = parseChannels(channels);
    if (parsed === null) {
      setMessage(t("filters.invalidChannels"));
      return false;
    }
    try {
      await setFilter({ ...rest, ids, channels: parsed });
      setMessage("");
      return true;
    } catch (e) {
      // The previous filter stays active in the backend.
      setMessage(String(e));
      return false;
    }
  };

  /** Applies `next` (by default the panel as it is on screen) and turns the filter on. */
  const apply = async (next: FilterDraft = draft) => {
    if (await send(next)) {
      setApplied(draftKey(next));
      setEnabled(true);
    }
  };

  /** Lets every frame through again; the panel keeps its rules for the next time. */
  const turnOff = async () => {
    if (await send(DEFAULTS)) setEnabled(false);
  };

  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    void apply();
  };

  /** Puts `next` in the panel, without sending it. */
  const fill = (next: FilterDraft) => {
    setIdMode(next.idMode);
    setRules(next.rules);
    setMask(next.mask);
    setFormat(next.format);
    setDirection(next.direction);
    setKinds(next.kinds);
    setChannels(next.channels);
  };

  /**
   * A saved filter is shown and applied at once; "none" empties the panel and turns it off.
   * The panel changes only once the backend has answered, together with the on/off state, so
   * that it never shows the new fields against the old state (a flash of "Changes not applied").
   */
  const loadProfile = async (next: FilterDraft | null) => {
    const target = next ?? DEFAULTS;
    const ok = await send(target);
    fill(target);
    if (ok) {
      setApplied(draftKey(target));
      setEnabled(next !== null);
    }
  };

  /** Empties the panel only: the backend filter changes when it is applied. */
  const reset = () => fill(DEFAULTS);

  const kindOptions = [
    { key: "data", label: t("filters.data") },
    { key: "remote", label: t("filters.remote") },
    { key: "error", label: t("filters.error") },
  ] as const;

  return (
    <form onSubmit={onSubmit} className="flex flex-col gap-3">
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">
          {t("filters.title")}
        </h2>
        <div className="flex items-center gap-2">
          {pending && (
            <Badge tone="warn" dot>
              {t("filters.pending")}
            </Badge>
          )}
          <label className="flex items-center gap-2 rounded-md px-1.5 py-0.5 hover:bg-secondary">
            <span className={enabled ? "font-medium text-primary" : "text-muted-foreground"}>
              {enabled ? t("filters.on") : t("filters.off")}
            </span>
            <Switch
              checked={enabled}
              onCheckedChange={(on) => void (on ? apply() : turnOff())}
              aria-label={t("filters.toggle")}
            />
          </label>
        </div>
      </div>

      <FilterProfiles
        draft={draft}
        onLoad={(next) => void loadProfile(next)}
        // While the filter is on, what is saved is also what runs on the bus.
        onSave={() => {
          if (enabled) void apply();
        }}
      />

      <Field label={t("filters.ids")}>
        <Segmented
          label={t("filters.idMode")}
          value={idMode}
          onChange={setIdMode}
          options={[
            { value: "hide", label: t("filters.hideListed") },
            { value: "only", label: t("filters.onlyListed") },
          ]}
        />
        <FilterRules rules={rules} onChange={setRules} />
      </Field>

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
        {pending && (
          <Button type="submit" className="flex-1">
            <Check aria-hidden />
            {t("filters.apply")}
          </Button>
        )}
        <Button type="button" variant="ghost" onClick={reset} className="ml-auto">
          <RotateCcw aria-hidden />
          {t("filters.reset")}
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
