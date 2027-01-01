import { expect, test } from "vitest";
import { readUpdateOptions, updateOptionsKey } from "./updateOptions";

function profile() {
  const values = new Map<string, string>();
  return {
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => {
      values.set(key, value);
    },
  };
}

test("fresh profiles use Stable even in experimental builds", () => {
  const store = profile();
  for (const version of [
    "0.9.2-dev.8",
    "0.9.9",
    "1.0.0-dev.1",
    "1.0.0-rc.1",
    "1.1.0-dev.1",
  ]) {
    expect(readUpdateOptions(version, store, true).preview).toBe(false);
  }
  expect(store.getItem(updateOptionsKey)).toBeNull();
  expect(readUpdateOptions("1.0.0", store, true).preview).toBe(false);
});

test.each(["1.0.0", "1.0.2", "1.2.3", "2.0.0"])(
  "migrate once on %s before startup checks",
  (version) => {
    const store = profile();
    const saved = {
      preview: true,
      automatic: false,
      notify: false,
      download: true,
    };
    store.setItem(updateOptionsKey, JSON.stringify(saved));
    const initial = readUpdateOptions(version, store);
    expect(initial).toMatchObject({ ...saved, preview: false });
    expect(readUpdateOptions(version, store, true)).toEqual(initial);
    expect(JSON.parse(store.getItem(updateOptionsKey)!)).toEqual(initial);
    store.setItem(
      updateOptionsKey,
      JSON.stringify({ ...initial, preview: true }),
    );
    for (const next of [version, "2.1.0-dev.1", "2.1.0"]) {
      expect(readUpdateOptions(next, store, true)).toMatchObject(saved);
    }
  },
);

test("preserve legacy startup opt-out even when storage is read-only", () => {
  const store = profile();
  store.setItem("check-github-at-start", "0");
  store.setItem = () => {
    throw new Error("quota");
  };
  expect(readUpdateOptions("1.0.0", store, true)).toMatchObject({
    automatic: false,
    preview: false,
  });
});
