import { expect, test } from "vitest";
import { series, difficultyHistory } from "./analyticsSeries";
const bins = [
  { at: 60, mode: "CPU", seconds: 2, cpu: 40, gpu: 0, hashes: 2e6 },
  { at: 60, mode: "Hybrid", seconds: 4, cpu: 80, gpu: 120, hashes: 22e6 },
  { at: 180, mode: "GPU", seconds: 1, cpu: 10, gpu: 90, hashes: 5e6 },
];
test("uses elapsed seconds and work instead of averaging mode ratios", () => {
  expect(series(bins, 60, "All modes", "Power").map((p) => p.value)).toEqual([
    40,
    null,
    100,
  ]);
  expect(series(bins, 60, "All modes", "Efficiency")[0].value).toBe(0.1);
  expect(series(bins, 60, "Hybrid", "Energy")[0].value).toBeCloseTo(200 / 3600);
  expect(series(bins, 60, "CPU", "Power")[0].value).toBe(20);
  expect(series([], 60, "GPU", "Energy")).toEqual([]);
});
test("orders UTC network intervals, drops duplicates and leaves gaps", () => {
  const points = [
    "2026-01-02T00:00Z",
    "bad",
    "2026-01-01T00:00",
    "2026-01-01T00:00Z",
  ].map((at, i) => ({ at, difficulty: String(100 + i), hashrate: 1 }));
  expect(difficultyHistory(points).map((p) => p.value)).toEqual([
    103,
    null,
    100,
  ]);
});

test("keeps consecutive six-second difficulty changes across ASERT activation", () => {
  const points = ["300", "281", "315"].map((difficulty, i) => ({
    at: 1800000000 + i * 6, difficulty, hashrate: 1,
  }));
  expect(difficultyHistory(points).map(p => p.value)).toEqual([300, 281, 315]);
});
