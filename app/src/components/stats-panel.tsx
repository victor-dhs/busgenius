import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useStats } from "@/hooks/use-stats";

const DEMO_RATE_HZ = 1000;
const integer = new Intl.NumberFormat("en-US");

export function StatsPanel() {
  const { stats, error } = useStats();
  const [actionError, setActionError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);
  const running = stats?.generatorRunning ?? false;
  const message = error ?? actionError;

  const run = async (command: string, args?: Record<string, unknown>) => {
    setPending(true);
    setActionError(null);
    try {
      await invoke(command, args);
    } catch (e) {
      setActionError(String(e));
    } finally {
      setPending(false);
    }
  };

  return (
    <Card className="max-w-md">
      <CardHeader>
        <CardTitle>Virtual bus</CardTitle>
        <CardDescription>Demo generator → acquisition engine</CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <dl className="grid grid-cols-2 gap-4">
          <div>
            <dt className="text-sm text-muted-foreground">Frames received</dt>
            <dd className="text-2xl font-semibold tabular-nums">
              {stats ? integer.format(stats.framesRx) : "—"}
            </dd>
          </div>
          <div>
            <dt className="text-sm text-muted-foreground">Frames / s</dt>
            <dd className="text-2xl font-semibold tabular-nums">
              {stats ? integer.format(Math.round(stats.framesPerSec)) : "—"}
            </dd>
          </div>
        </dl>
        <div className="flex gap-2">
          <Button
            disabled={pending || running}
            onClick={() => void run("start_generator", { rateHz: DEMO_RATE_HZ })}
          >
            Start
          </Button>
          <Button
            variant="outline"
            disabled={pending || !running}
            onClick={() => void run("stop_generator")}
          >
            Stop
          </Button>
        </div>
        {message && (
          <p role="alert" className="text-sm text-destructive">
            {message}
          </p>
        )}
      </CardContent>
    </Card>
  );
}
