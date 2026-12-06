import { Plus, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { formatIdRange, parseIdRange, type IdRule } from "@/lib/id-rules";
import { cn } from "@/lib/utils";

interface Props {
  rules: IdRule[];
  onChange: (rules: IdRule[]) => void;
}

/** The id list of the filter panel: an input to add an id or a range, then the listed ids. */
export function FilterRules({ rules, onChange }: Props) {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const [invalid, setInvalid] = useState(false);

  const add = () => {
    const range = parseIdRange(text);
    if (!range) {
      setInvalid(true);
      return;
    }
    onChange([...rules, { key: crypto.randomUUID(), ...range, enabled: true }]);
    setText("");
    setInvalid(false);
  };

  const update = (key: string, patch: Partial<IdRule>) =>
    onChange(rules.map((r) => (r.key === key ? { ...r, ...patch } : r)));

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex gap-1.5">
        <Input
          aria-label={t("filters.addId")}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setInvalid(false);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add();
            }
          }}
          placeholder={t("filters.idsPlaceholder")}
          aria-invalid={invalid}
          className="font-mono"
        />
        <Button type="button" variant="outline" onClick={add}>
          <Plus aria-hidden />
          {t("filters.add")}
        </Button>
      </div>
      {invalid && (
        <p role="alert" className="text-destructive">
          {t("filters.invalidId")}
        </p>
      )}

      {rules.length > 0 && (
        <ul aria-label={t("filters.rules")} className="flex flex-col rounded-md border">
          {rules.map((r) => (
            <li
              key={r.key}
              className={cn(
                "flex h-7 items-center gap-2 border-b px-2 last:border-b-0",
                !r.enabled && "opacity-50",
              )}
            >
              <input
                type="checkbox"
                checked={r.enabled}
                onChange={(e) => update(r.key, { enabled: e.target.checked })}
                aria-label={t("filters.enableRule", { id: formatIdRange(r) })}
                className="size-3.5 accent-primary"
              />
              <span className="flex-1 font-mono">{formatIdRange(r)}</span>
              <button
                type="button"
                onClick={() => onChange(rules.filter((x) => x.key !== r.key))}
                aria-label={t("filters.removeRule", { id: formatIdRange(r) })}
                className="text-muted-foreground hover:text-foreground"
              >
                <X aria-hidden className="size-3.5" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
