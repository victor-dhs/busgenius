import { cn } from "@/lib/utils";

const KIND_TONE: Record<string, string> = { ERR: "text-destructive", RTR: "text-remote" };

/** Classes of a frame row: striped on odd `stripe`, colored by frame kind. */
export function rowClass(kind: string, stripe: number): string {
  return cn(
    "whitespace-nowrap border-b border-border/40 hover:bg-secondary",
    stripe % 2 === 1 && "bg-muted/40",
    KIND_TONE[kind],
  );
}
