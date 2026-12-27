import { ChevronRight, Search } from "lucide-react";
import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { findMessages, type DatabaseInfo, type FoundMessage } from "@/api";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useLatestRequest } from "@/hooks/use-latest-request";
import { formatCount } from "@/lib/format";
import { cn } from "@/lib/utils";

import { MessageContent } from "./message-content";

/** Messages listed at first, and added by each "Show more". */
const PAGE = 200;

interface RowProps {
  message: FoundMessage;
  databases: DatabaseInfo[];
}

/** One message; a click unfolds its signals. */
function MessageRow({ message, databases }: RowProps) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <li className="border-b last:border-b-0">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex w-full items-start gap-2 px-2 py-1 text-left hover:bg-secondary"
      >
        <ChevronRight
          aria-hidden
          className={cn("mt-0.5 size-3.5 shrink-0 text-muted-foreground", open && "rotate-90")}
        />
        <span className="w-16 shrink-0 font-mono text-muted-foreground">{message.id}</span>
        <span className="min-w-0 flex-1 break-words">
          {message.name}
          {message.matches.length > 0 && (
            <span className="block text-primary">
              {t("databases.matches", { names: message.matches.join(", ") })}
            </span>
          )}
        </span>
        <span className="shrink-0 text-muted-foreground">
          {t("databases.signals", {
            count: message.signals,
            formatted: formatCount(message.signals),
          })}
        </span>
      </button>
      {open && (
        // Another search starts again from the page of the signal it found.
        <MessageContent key={message.matches.join()} message={message} databases={databases} />
      )}
    </li>
  );
}

/** The messages of every file, in file order, with a search on them and their signals. */
export function Messages({ databases }: { databases: DatabaseInfo[] }) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const [limit, setLimit] = useState(PAGE);
  const [found, setFound] = useState<Awaited<ReturnType<typeof findMessages>> | null>(null);
  // `databases` changes when files are added, read again or removed: the list is asked again.
  const request = useMemo(() => ({ query, limit, databases }), [query, limit, databases]);
  useLatestRequest(request, (r) => findMessages(r.query, r.limit), setFound);

  const messages = found?.messages ?? [];
  const total = found?.total ?? 0;
  return (
    <div className="flex flex-col gap-2">
      <div className="sticky -top-3 z-10 flex items-center gap-3 bg-panel py-1.5">
        <label className="relative min-w-0 flex-1">
          <Search
            aria-hidden
            className="pointer-events-none absolute left-2 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground"
          />
          <Input
            type="search"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setLimit(PAGE);
            }}
            placeholder={t("databases.search")}
            aria-label={t("databases.search")}
            className="pl-7"
          />
        </label>
        <span className="whitespace-nowrap text-muted-foreground">
          {messages.length < total
            ? t("databases.found", {
                shown: formatCount(messages.length),
                formatted: formatCount(total),
              })
            : t("databases.messages", { count: total, formatted: formatCount(total) })}
        </span>
      </div>

      {found && total === 0 && <p className="text-muted-foreground">{t("databases.noMatch")}</p>}

      {databases.map((database) => {
        const own = messages.filter((m) => m.path === database.path);
        if (own.length === 0) return null;
        return (
          <section key={database.path} aria-label={database.name}>
            {databases.length > 1 && (
              <h3 className="mb-1 font-medium text-muted-foreground">{database.name}</h3>
            )}
            <ul className="rounded-md border">
              {own.map((m) => (
                <MessageRow key={`${m.index} ${m.name}`} message={m} databases={databases} />
              ))}
            </ul>
          </section>
        );
      })}

      {messages.length < total && (
        <Button variant="outline" onClick={() => setLimit(limit + PAGE)}>
          {t("databases.showMore")}
        </Button>
      )}
    </div>
  );
}
