import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
export type Config = {
  cpu: boolean;
  devices: { hybrid: boolean; extra: string[]; caps: Record<string, number> };
  smart: { enabled: boolean; active: number; minutes: number; margin: number };
  threads: number;
  week: { enabled: boolean; days: (Config["schedule"] | null)[] };
  schedule: {
    enabled: boolean;
    day: number;
    night: number;
    daylight: number;
    overnight: number;
  };
  gpu: string;
  address: string;
  load: number;
  limit: number;
  refresh: number;
  tray: boolean;
};
export type Card = {
  uuid: string;
  index: number;
  name: string;
  usage: number | null;
  temp: number | null;
  watts: number | null;
  used: number | null;
  total: number | null;
  driver: string;
  compute: string;
};
export const METAL_ID = "apple-metal";
export function supportedGpu(g: Card) {
  return g.uuid === METAL_ID ? g.compute === "Metal" : Number(g.compute) >= 7.5;
}
export type Live = {
  workers: {
    id: string;
    load: number;
    rate: number | null;
    pid: number | null;
    reason: string | null;
  }[];
  phase:
    | "Idle"
    | "Preparing"
    | "Synchronizing"
    | "Recovering"
    | "Starting"
    | "Mining"
    | "Stopping"
    | "Error";
  diagnosis?: string | null;
  retry_in?: number | null;
  attempts?: number;
  last_head_change?: number | null;
  started: number;
  rate: number | null;
  blocks: number;
  node: number | null;
  cuda: number | null;
  peers: number | null;
  height: number | null;
  target: number | null;
  logs: [number, string][];
  error: string | null;
};
export type Snapshot = {
  networkNotices?: {
    checked: number | null;
    failed: boolean;
    latest: string[];
    delivery_failed: boolean;
  };
  trayAvailable: boolean;
  capacity: number;
  workload: number;
  scheduled: boolean;
  walletEpoch: number;
  consoleRequest: number;
  live: Live;
  devices: Card[];
  sensorError: string | null;
};
export type Status = {
  bestBlock: number;
  finalizedBlock: number;
  validatorCount: number;
  publicNodePeers: number[];
  finalityLag: number;
  status: string;
  observedAt: string;
  rewards: { powPaid: string; treasuryPaid: string };
};
export type Race = {
  networkHashrate: number;
  averageBlockTime: number;
  minerCount: number;
  difficulty: string;
  blocks: number;
  startBlock: number;
  endBlock: number;
  miners: {
    address: string;
    blocks: number;
    share: number;
    estimatedHashrate: number;
    balance: string;
  }[];
};
export type Supply = { totalSupply: string; circulatingSupply: string };
export type Block = { number: number; hash: string; timestamp: string };
export type Account = {
  pending: boolean;
  rewards: {
    total: string;
    recent: { time: string; block: number; amount: string }[];
  };
  balance: string;
  address: string;
  deposits: { time: string; block: number; amount: string }[];
};
export type Point = {
  at: string | number;
  hashrate: number;
  difficulty?: string;
};
export type FoundBlock = {
  at: number;
  height: number | null;
  rate: number | null;
  matchAmount: string | null;
};
export type History = {
  sensors?: { at: number; temp: number | null; watts: number | null }[];
  found?: FoundBlock[];
  rows: {
    start: number;
    end: number;
    blocks: number;
    rate: number | null;
    peak: number;
    outcome: string;
    devices?: { label: string; rate: number | null; peak: number | null }[];
    gpu: string;
    address: string;
  }[];
  points: Point[];
};
type Entry<T> = { value?: T; error?: string; time: number };
const cache = new Map<string, Entry<unknown>>();
export function retry(interval: number, failures: number) {
  return failures === 0
    ? interval
    : Math.max(interval, Math.min(300, interval * 2 ** Math.min(6, failures)));
}
export function usePoll<T>(
  command: string,
  seconds: number,
  topic = "",
  key = "",
  enabled = true,
) {
  const id = command + ":" + topic + ":" + key;
  const [, rerender] = useState(0);
  useEffect(() => {
    if (!enabled) return;
    let current = true,
      timer: number,
      failed = 0;
    async function poll() {
      try {
        const value = await invoke<T>(command, topic ? { topic } : undefined);
        if (!current) return;
        cache.set(id, { value, time: Date.now() });
        failed = 0;
      } catch (e) {
        if (!current) return;
        failed++;
        cache.set(id, {
          value: cache.get(id)?.value,
          time: cache.get(id)?.time ?? 0,
          error: String(e),
        });
      }
      rerender((n) => n + 1);
      timer = window.setTimeout(poll, retry(seconds, failed) * 1000);
    }
    const delay =
      seconds >= 300
        ? Math.max(0, (cache.get(id)?.time ?? 0) + seconds * 1000 - Date.now())
        : 0;
    timer = window.setTimeout(poll, delay);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [id, enabled, seconds, topic, command]);
  return (enabled ? cache.get(id) : undefined) as Entry<T> | undefined;
}
export const fmt = (n?: number | string | null) =>
  n == null ? "—" : n.toLocaleString("en-US");
export const rate = (n?: number | null) =>
  n == null
    ? "—"
    : n >= 1e12
      ? (n / 1e12).toFixed(2) + " TH/s"
      : n >= 1e9
        ? (n / 1e9).toFixed(2) + " GH/s"
        : n >= 1e6
          ? (n / 1e6).toFixed(2) + " MH/s"
          : fmt(n) + " H/s";
export function coins(units?: string) {
  if (!units || !/^\d+$/.test(units)) return "—";
  const s = units.padStart(13, "0"),
    fraction = s.slice(-12).replace(/0+$/, "");
  return (
    BigInt(s.slice(0, -12)).toLocaleString("en-US") +
    (fraction ? "." + fraction : "")
  );
}
export const short = (s: string) => s.slice(0, 12) + "…" + s.slice(-7);
export const duration = (s: number) =>
  [Math.floor(s / 3600), Math.floor(s / 60) % 60, s % 60]
    .map((v) => String(Math.max(0, v)).padStart(2, "0"))
    .join(":");
export const clock = (n: number | string) =>
  new Date(typeof n === "number" ? n * 1000 : n).toLocaleTimeString("en-GB");
