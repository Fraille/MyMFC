import { test, expect } from "vitest";
import { record, estimate, eta } from "./sync";
const a = { at: 1000, height: 300 };
test("uses actual time and avoids estimates during warm-up", () => {
  const b = record([a], { at: 3500, height: 410 });
  expect(estimate(b, 1500)).toBeUndefined();
  expect(estimate(record(b, { at: 7000, height: 600 }), 1500)).toEqual({
    speed: 50,
    seconds: 18,
  });
});
test("paused sync, missing target and catch-up have no ETA", () => {
  const b = record([a], { at: 9000, height: 300 });
  expect(estimate(b, 800)?.seconds).toBeUndefined();
  expect(estimate(b, 0)).toBeUndefined();
  expect(
    estimate(record(b, { at: 11000, height: 500 }), 500)?.seconds,
  ).toBeUndefined();
  expect(estimate(record(b, { at: 11000, height: 500 }), 900)?.seconds).toBe(
    20,
  );
});
test("reset on reconnect or rollback and bound the window", () => {
  expect(record([a], { at: 12000, height: 350 })).toHaveLength(1);
  expect(record([a], { at: 5000, height: 220 })).toHaveLength(1);
  let points = [a];
  for (let t = 2; t < 100; t++)
    points = record(points, { at: t * 1000, height: t + 300 });
  expect(points).toHaveLength(31);
  expect(eta(22)).toBe("< 1 min");
  expect(eta(3610)).toBe("~1 h 1 min");
});
