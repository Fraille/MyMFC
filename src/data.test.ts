import { test, expect } from "vitest";
import { coins, retry, duration, rate } from "./data";
test("exact MFC amounts", () => {
  expect(coins("1")).toBe("0.000000000001");
  expect(coins("99999999999999999999")).toBe("99,999,999.999999999999");
  expect(coins("1000000000000")).toBe("1");
  expect(coins("0")).toBe("0");
  expect(coins("3.2")).toBe("—");
});
test("failure backoff and analytics cache", () => {
  expect(retry(30, 2)).toBe(120);
  expect(retry(30, 12)).toBe(300);
  expect(retry(300, 0)).toBe(300);
});
test("elapsed time and missing rates", () => {
  expect(duration(90001)).toBe("25:00:01");
  expect(rate(null)).toBe("—");
  expect(rate(0)).toBe("0 H/s");
});
