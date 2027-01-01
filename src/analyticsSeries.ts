import type { Point } from "./data";

export type Bin = {
  at: number;
  mode: string;
  seconds: number;
  cpu: number;
  gpu: number;
  hashes: number;
};
export type Metric = "Power" | "Energy" | "Efficiency";
export function series(
  bins: Bin[],
  step: number,
  filter: string,
  metric: Metric,
) {
  const groups = new Map<
    number,
    { seconds: number; joules: number; hashes: number }
  >();
  for (const b of bins) {
    if (filter !== "All modes" && filter !== b.mode) continue;
    if (!(b.seconds > 0 && b.cpu + b.gpu > 0)) continue;
    const g = groups.get(b.at) ?? { seconds: 0, joules: 0, hashes: 0 };
    g.seconds += b.seconds;
    g.joules += b.cpu + b.gpu;
    g.hashes += b.hashes;
    groups.set(b.at, g);
  }
  const result: { t: number; value: number | null; seconds?: number }[] = [];
  for (const [at, g] of [...groups].sort(([a], [b]) => a - b)) {
    const prev = result.at(-1);
    if (prev && at * 1000 - prev.t > step * 1000)
      result.push({ t: prev.t + step * 1000, value: null });
    result.push({
      t: at * 1000,
      seconds: g.seconds,
      value:
        metric === "Power"
          ? g.joules / g.seconds
          : metric === "Energy"
            ? g.joules / 3600
            : g.hashes / g.joules / 1e6,
    });
  }
  return result;
}

export function difficultyHistory(points: Point[]) {
  const byTime = new Map<number, number>();
  for (const p of points) {
    const at =
      typeof p.at === "number"
        ? p.at * 1000
        : Date.parse(/(Z|[+-]\d\d:\d\d)$/i.test(p.at) ? p.at : p.at + "Z");
    const v = Number(p.difficulty);
    if (Number.isFinite(at) && Number.isFinite(v) && v > 0) byTime.set(at, v);
  }
  const data: { t: number; value: number | null }[] = [];
  for (const [t, value] of [...byTime].sort(([a], [b]) => a - b)) {
    const prev = data.at(-1);
    if (prev && t - prev.t > 12 * 3600000)
      data.push({ t: prev.t + 8 * 3600000, value: null });
    data.push({ t, value });
  }
  return data;
}
