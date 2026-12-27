import { FolderOpen, RotateCw, TriangleAlert, X } from "lucide-react";
import { use } from "react";
import { useTranslation } from "react-i18next";

import type { DatabaseInfo } from "@/api";
import { Button } from "@/components/ui/button";
import { formatCount } from "@/lib/format";

import { DatabasesContext } from "./databases-context";
import { Messages } from "./messages";

/** Lines shown at most in a list of problems: a badly damaged file can have thousands. */
const MAX_LINES = 100;

/** Problems behind a title that says what they mean; the title is always visible. */
function Problems({ title, lines }: { title: string; lines: string[] }) {
  const { t } = useTranslation();
  const more = lines.length - MAX_LINES;
  return (
    <details className="rounded-md border border-warn/40 bg-warn/10 p-2">
      <summary className="cursor-pointer font-medium text-warn">
        <TriangleAlert aria-hidden className="mr-1.5 inline size-3.5 align-text-bottom" />
        {title}
      </summary>
      <ul className="mt-1 max-h-40 overflow-auto pl-5 text-muted-foreground">
        {lines.slice(0, MAX_LINES).map((line, i) => (
          <li key={i} className="break-words">
            {line}
          </li>
        ))}
        {more > 0 && <li>{t("databases.more", { formatted: formatCount(more) })}</li>}
      </ul>
    </details>
  );
}

interface FileProps {
  file: DatabaseInfo;
  busy: boolean;
  onReload: () => void;
  onRemove: () => void;
}

function DatabaseFile({ file, busy, onReload, onRemove }: FileProps) {
  const { t } = useTranslation();
  const count = (key: "messages" | "signals" | "warnings", n: number) =>
    t(`databases.${key}`, { count: n, formatted: formatCount(n) });
  const reload = t("databases.reload", { name: file.name });
  const remove = t("databases.remove", { name: file.name });

  return (
    <li className="flex flex-col gap-1.5 rounded-md border p-2">
      <div className="flex items-center gap-1">
        <div className="min-w-0 flex-1">
          <p title={file.path} className="truncate font-medium">
            {file.name}
          </p>
          {file.error === null && (
            <p className="text-muted-foreground">
              {count("messages", file.messages)}, {count("signals", file.signals)}
            </p>
          )}
        </div>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy}
          onClick={onReload}
          title={reload}
          aria-label={reload}
        >
          <RotateCw aria-hidden />
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={busy}
          onClick={onRemove}
          title={remove}
          aria-label={remove}
        >
          <X aria-hidden />
        </Button>
      </div>
      {file.error !== null && (
        <p role="alert" className="break-words text-destructive">
          {t("databases.failed", { message: file.error })}
        </p>
      )}
      {file.warnings.length > 0 && (
        <Problems title={count("warnings", file.warnings.length)} lines={file.warnings} />
      )}
    </li>
  );
}

/** The DBC files in use, with what is wrong in them, then the messages they describe. */
export function Databases() {
  const { t } = useTranslation();
  const state = use(DatabasesContext);
  if (!state) return null;
  const { databases, conflicts, busy, error } = state;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-2">
        <Button variant="outline" disabled={busy} onClick={state.add}>
          <FolderOpen aria-hidden />
          {t("databases.add")}
        </Button>
        {busy && <span className="text-muted-foreground">{t("databases.loading")}</span>}
      </div>

      {error && (
        <p role="alert" className="break-words text-destructive">
          {error}
        </p>
      )}

      {databases.length === 0 && !busy && (
        <div className="text-muted-foreground">
          <p className="font-medium text-foreground">{t("databases.empty")}</p>
          <p className="mt-1">{t("databases.emptyHint")}</p>
        </div>
      )}

      {conflicts.length > 0 && (
        <Problems
          title={t("databases.conflicts", {
            count: conflicts.length,
            formatted: formatCount(conflicts.length),
          })}
          lines={conflicts.map((c) => t("databases.conflict", { ...c }))}
        />
      )}

      {databases.length > 0 && (
        <ul aria-label={t("databases.files")} className="flex flex-col gap-2">
          {databases.map((file) => (
            <DatabaseFile
              key={file.path}
              file={file}
              busy={busy}
              onReload={() => state.reload(file.path)}
              onRemove={() => state.remove(file.path)}
            />
          ))}
        </ul>
      )}

      {databases.some((d) => d.messages > 0) && <Messages databases={databases} />}
    </div>
  );
}
