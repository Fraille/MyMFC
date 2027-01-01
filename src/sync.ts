import { useEffect, useState } from "react";
import type { Live } from "./data";

export type Sample = { at: number; height: number };

// Use elapsed wall time instead of counting polls. A slow or sleeping webview
// should not produce an optimistic ETA when it resumes.
export function record(samples: Sample[], sample: Sample) {
  const last = samples.at(-1);
  if (
    !last ||
    sample.at - last.at > 10_000 ||
    sample.height < last.height ||
    sample.at < last.at
  )
    return [sample];
  if (sample.at === last.at) return samples;
  return [...samples.filter((p) => sample.at - p.at <= 30_000), sample];
}

export function estimate(samples: Sample[], target: number) {
  const last = samples.at(-1),
    first = samples[0];
  if (!last || last.at - first.at < 5000 || !target) return;
  const recent = samples.find((p) => last.at - p.at <= 10_000);
  const elapsed = (last.at - first.at) / 1000;
  const speed =
    recent?.height === last.height ? 0 : (last.height - first.height) / elapsed;
  const remaining = Math.max(0, target - last.height);
  return {
    speed,
    seconds:
      speed > 0 && remaining > 0 ? Math.ceil(remaining / speed) : undefined,
  };
}

export function eta(seconds: number) {
  if (seconds < 60) return "< 1 min";
  const minutes = Math.ceil(seconds / 60);
  if (minutes < 60) return "~" + minutes + " min";
  return "~" + Math.floor(minutes / 60) + " h " + (minutes % 60) + " min";
}
export function useSync(live?: Live, at?: number, failed?: string) {
  const [samples, setSamples] = useState<Sample[]>([]);
  const height = live?.height;
  const session = live?.phase === "Synchronizing" ? live.started : undefined;
  const connected = !!live?.peers && !!live.target && !failed;
  useEffect(() => {
    setSamples([]);
  }, [session]);
  useEffect(() => {
    if (!session || height == null || !at || !connected) {
      setSamples([]);
      return;
    }
    setSamples((prev) => record(prev, { at, height }));
  }, [session, at, height, connected]);
  return connected && session
    ? estimate(samples, live?.target ?? 0)
    : undefined;
}
