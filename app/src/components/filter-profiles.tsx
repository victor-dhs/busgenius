import { Save, SaveAll, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect } from "@/components/ui/native-select";
import { draftKey, type FilterDraft } from "@/lib/filter-draft";
import {
  loadProfiles,
  removeProfile,
  saveProfiles,
  upsertProfile,
  type FilterProfile,
} from "@/lib/filter-profiles";

interface Props {
  draft: FilterDraft;
  onLoad: (draft: FilterDraft | null) => void;
  onSave: () => void;
}

/** Saved filters: pick one to apply it, save the panel into one, or delete one. */
export function FilterProfiles({ draft, onLoad, onSave }: Props) {
  const { t } = useTranslation();
  const [profiles, setProfiles] = useState(loadProfiles);
  const [selected, setSelected] = useState("");
  const [newName, setNewName] = useState<string | null>(null);

  const current = profiles.find((p) => p.name === selected);
  const modified = current !== undefined && draftKey(current.draft) !== draftKey(draft);

  const store = (next: FilterProfile[]) => {
    setProfiles(next);
    saveProfiles(next);
  };

  const pick = (name: string) => {
    setSelected(name);
    onLoad(profiles.find((p) => p.name === name)?.draft ?? null);
  };

  const save = (name: string) => {
    store(upsertProfile(profiles, { name, draft }));
    setSelected(name);
    onSave();
  };

  const saveAs = () => {
    const name = newName?.trim();
    if (!name) return;
    save(name);
    setNewName(null);
  };

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-center gap-1">
        <NativeSelect
          aria-label={t("filters.profile")}
          value={selected}
          onChange={(e) => pick(e.target.value)}
          className="min-w-0 flex-1"
        >
          <option value="">{t("filters.noProfile")}</option>
          {profiles.map((p) => (
            <option key={p.name} value={p.name}>
              {p.name === selected && modified ? `${p.name} *` : p.name}
            </option>
          ))}
        </NativeSelect>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={!modified}
          onClick={() => current && save(current.name)}
          title={t("filters.saveProfile")}
          aria-label={t("filters.saveProfile")}
        >
          <Save aria-hidden />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={() => setNewName(newName === null ? "" : null)}
          title={t("filters.saveProfileAs")}
          aria-label={t("filters.saveProfileAs")}
          aria-expanded={newName !== null}
        >
          <SaveAll aria-hidden />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled={!current}
          onClick={() => {
            store(removeProfile(profiles, selected));
            setSelected("");
          }}
          title={t("filters.deleteProfile")}
          aria-label={t("filters.deleteProfile")}
        >
          <Trash2 aria-hidden />
        </Button>
      </div>

      {newName !== null && (
        <div className="flex gap-1.5">
          <Input
            autoFocus
            aria-label={t("filters.profileName")}
            placeholder={t("filters.profileName")}
            value={newName}
            onChange={(e) => setNewName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                saveAs();
              } else if (e.key === "Escape") {
                setNewName(null);
              }
            }}
          />
          <Button type="button" variant="outline" onClick={saveAs} disabled={!newName.trim()}>
            {t("filters.save")}
          </Button>
        </div>
      )}
    </div>
  );
}
