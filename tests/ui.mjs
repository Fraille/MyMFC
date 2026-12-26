// Headless rendering only. The tests have no Tauri process or access to the mining profile.
import { chromium } from "playwright-core";
import { preview } from "vite";
import { mkdir } from "node:fs/promises";
import assert from "node:assert/strict";

function fixtures() {
  const now = Math.floor(Date.now() / 1000);
  const address = "mfcx1" + "q".repeat(59);
  const settings = {
    cpu: false,
    threads: 1,
    schedule: {
      enabled: false,
      day: 480,
      night: 1320,
      daylight: 75,
      overnight: 100,
    },
    gpu: "test",
    address,
    load: 75,
    limit: 82,
    tray: false,
    refresh: 30,
  };
  const points = Array.from({ length: 90 }, (_, i) => ({
    at: now - (89 - i) * 60,
    hashrate:
      1840000000 +
      Math.round(
        (Math.sin(i * 0.43) + Math.cos(i * 1.77) + Math.sin(i * 2.62) * 0.56) *
          14000000,
      ),
  }));
  const row = {
    start: now - 5123,
    end: now,
    blocks: 2,
    rate: 1840000000,
    peak: 61,
    address,
    gpu: "NVIDIA GeForce RTX 4060 Ti",
    outcome: "Active",
  };
  const history = {
    rows: [
      row,
      { ...row, start: now - 56007, end: now - 28600, outcome: "Stopped" },
    ],
    points,
    sensors: points.map((p) => ({ at: p.at, temp: 57, watts: 122 })),
    found: [
      { at: now - 700, height: 398421, rate: 1840000000, matchAmount: null },
      {
        at: now - 2130,
        height: 398221,
        rate: 1830000000,
        matchAmount: "856164383561",
      },
    ],
  };
  const device = {
    name: row.gpu,
    index: 0,
    uuid: "test",
    usage: 76,
    temp: 57,
    watts: 122.4,
    total: 16380,
    used: 3562,
    compute: "8.9",
    driver: "617.14",
  };
  const account = {
    address,
    balance: "12329402382361025",
    rewards: {
      total: "1712328767122",
      recent: [
        {
          block: 398221,
          amount: "856164383561",
          time: new Date().toISOString(),
        },
      ],
    },
  };
  const stamp = new Date().toISOString();
  const network = {
    account,
    status: {
      bestBlock: 398491,
      finalizedBlock: 398488,
      validatorCount: 4,
      publicNodePeers: [62, 64, 68, 75],
      finalityLag: 3,
      status: "synced",
      observedAt: stamp,
      rewards: {
        powPaid: "353297945205213772",
        treasuryPaid: "170494744102425528",
      },
    },
    supply: {
      totalSupply: "710938179182542960",
      circulatingSupply: "531327272337651179",
    },
    blocks: [{ number: 398488, timestamp: stamp, hash: "0x" + "4".repeat(64) }],
    race: {
      networkHashrate: 491234123000,
      difficulty: "3026889907993",
      averageBlockTime: 6.08,
      blocks: 2000,
      minerCount: 24,
      miners: Array.from({ length: 24 }, (_, i) => ({
        address: i === 3 ? address : "mfcx1" + "a".repeat(58) + i,
        blocks: 200 - i * 6,
        share: 10 - i * 0.3,
        estimatedHashrate: 49123412288 - i * 1e9,
        balance: "5682363013694357",
      })),
    },
  };
  window.phase = "Mining";
  window.calls = [];
  window.__TAURI_INTERNALS__ = {
    async invoke(cmd, args) {
      window.calls.push(cmd);
      switch (cmd) {
        case "snapshot": {
          const phase = window.phase;
          const syncing = phase === "Synchronizing";
          const mining = phase === "Mining";
          const active = !["Idle", "Error", "Recovering"].includes(phase);
          return {
            capacity: 8,
            workload: settings.load,
            consoleRequest: window.logsRequested || 0,
            devices: settings.cpu ? [] : [device],
            live: {
              phase,
              diagnosis:
                phase === "Recovering"
                  ? "CUDA worker exited unexpectedly"
                  : syncing
                    ? "Catching up with the chain"
                    : phase === "Starting"
                      ? "Worker reported zero hashrate"
                      : null,
              attempts: phase === "Recovering" ? 2 : 0,
              retry_in: phase === "Recovering" ? 12 : null,
              started: row.start,
              blocks: mining || phase === "Recovering" ? 2 : 0,
              rate: mining ? 1840061234 : phase === "Starting" ? 0 : null,
              height: active
                ? syncing
                  ? 175184 + Math.round(performance.now() * 0.226)
                  : 398490
                : null,
              target: active ? 398491 : null,
              peers: active ? 8 : null,
              node: active ? 10936 : null,
              cuda: mining ? 33308 : null,
              logs: [
                [now - 7, "Node  Imported block #398490"],
                [now - 2, "CUDA  MFC_CUDA_HASHRATE load=75 hps=1840061234"],
              ],
              error:
                phase === "Error"
                  ? "CUDA worker exited. Check your driver and console."
                  : null,
            },
          };
        }
        case "history":
          return ["Idle", "Error"].includes(window.phase)
            ? { ...history, rows: history.rows.slice(1) }
            : history;
        case "save":
          Object.assign(settings, args.config);
          window.saved = args.config;
          return;
        case "external":
          window.site = args.site;
          return;
        case "integrity":
          return;
        case "configuration":
          return { root: "C:/Test/MyMFC", settings };
        case "public_data":
          return (
            network[args.topic] ??
            points.slice(-21).map((p, i) => ({
              ...p,
              hashrate: Math.round(p.hashrate * 250),
              at: new Date((now - (20 - i) * 8 * 3600) * 1000)
                .toISOString()
                .slice(0, 16),
              difficulty: String(3026889907993 + i * 220000000),
            }))
          );
        default:
          throw Error("No native calls are permitted in UI tests");
      }
    },
  };
}
const output = "src-tauri/target/parity/screens";
await mkdir(output, { recursive: true });
const server = await preview({
  preview: { host: "127.0.0.1", port: 0, open: false },
});
let browser;
try {
  browser = await chromium.launch({
    channel: "msedge",
    headless: true,
    args: ["--disable-gpu"],
  });
  const page = await browser.newPage({
    viewport: { width: 1216, height: 814 },
    locale: "en-US",
  });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.route("**/*", (route) =>
    new URL(route.request().url()).hostname === "127.0.0.1"
      ? route.continue()
      : route.abort(),
  );
  await page.addInitScript(fixtures);
  await page.goto(server.resolvedUrls.local[0]);
  await page.waitForSelector(".trace", { timeout: 6000 });
  await page.evaluate(() => document.fonts.ready);
  const capture = async (name) => {
    await page.mouse.move(2, 2);
    await page.waitForTimeout(150);
    await page.screenshot({ path: output + "/" + name + ".png" });
  };
  const go = async (p) =>
    page
      .getByRole("navigation")
      .getByRole("button", { name: p, exact: true })
      .click();
  const check = async (tag) => {
    const problems = await page.evaluate(() =>
      Array.from(
        document.querySelectorAll(
          "main,aside,.content,.heading,.metric,.statusbar,.pair,header,section,.device,.reading,.account-line,.recent",
        ),
      )
        .filter((el) => el.scrollWidth > el.clientWidth + 2)
        .map((el) => [el.className, el.scrollWidth - el.clientWidth]),
    );
    if (problems.length) errors.push([tag, problems]);
  };
  await page.getByRole("button", { name: "6h", exact: true }).click();
  assert.equal(
    await page
      .getByRole("button", { name: "6h", exact: true })
      .getAttribute("aria-pressed"),
    "true",
  );
  await page.getByRole("button", { name: "1h", exact: true }).click();
  await page.locator(".eventLine").last().hover();
  await page
    .locator(".chartHint")
    .getByText(/#398,221/)
    .waitFor({ timeout: 3000 });
  await page.getByTitle("Privacy mode").click();
  assert.match(await page.locator(".topNumbers").innerText(), /••••/);
  await page.getByTitle("Privacy mode").click();
  await page.getByRole("button", { name: "Temperature", exact: true }).click();
  await page
    .locator(".chartSummary")
    .getByText(/57.0 °C/)
    .first()
    .waitFor({ timeout: 3000 });
  await page.getByRole("button", { name: "Hashrate", exact: true }).click();
  await page.locator(".topNumbers button").last().click();
  await page
    .getByRole("dialog")
    .getByText("12,329.402382361025 MFC")
    .waitFor({ timeout: 3000 });
  await page.keyboard.press("Escape");
  for (const title of ["Toggle navigation", "Toggle mining controls"]) {
    await page.getByTitle(title).click();
    await check(title);
    await page.getByTitle(title).click();
  }
  const pages = [
    "Dashboard",
    "Mining setup",
    "Hardware",
    "History",
    "Overview",
    "Miners",
    "Blocks",
    "Node",
    "Logs",
    "Settings",
  ];
  for (const p of pages) {
    await go(p);
    await capture(p);
    await check(p);
  }
  await go("Dashboard");
  for (const phase of [
    "Synchronizing",
    "Recovering",
    "Idle",
    "Starting",
    "Preparing",
    "Stopping",
    "Error",
    "Mining",
  ]) {
    await page.evaluate((p) => (window.phase = p), phase);
    await page.waitForFunction(
      (p) => document.querySelector(".phase")?.textContent === p,
      phase,
      { timeout: 3500 },
    );
    if (phase === "Synchronizing")
      await page.getByText("Blocks / sec").waitFor({ timeout: 9000 });
    if (phase === "Recovering") {
      await page.getByText("Retry in 12s").waitFor({ timeout: 2000 });
      assert(
        await page.getByRole("button", { name: "Cancel recovery" }).isEnabled(),
      );
      assert(
        await page
          .locator(".control")
          .getByRole("button", { name: "CPU", exact: true })
          .isDisabled(),
      );
      await go("Logs");
      await check("Recovery logs");
      await go("Dashboard");
    }
    if (phase === "Starting")
      await page
        .getByText("Worker reported zero hashrate")
        .waitFor({ timeout: 2000 });
    await capture("state-" + phase);
    await check(phase);
  }
  for (const [width, height] of [
    [1366, 768],
    [1920, 1080],
    [2560, 1440],
    [1216, 814],
  ]) {
    for (const scale of [1, 1.25, 1.5]) {
      const viewport = {
        width: Math.floor(width / scale),
        height: Math.floor(height / scale),
      };
      await page.setViewportSize(viewport);
      for (const p of pages) {
        await go(p);
        await page.waitForTimeout(85);
        const name = [width, scale, p].join("-");
        await check(name);
        if (
          (width === 1366 && scale === 1.5) ||
          (p === "Dashboard" && scale === 1)
        )
          await capture(name);
      }
    }
  }
  assert.equal(
    await page.evaluate(() =>
      window.calls.some((c) =>
        ["start", "stop", "save", "clear_logs"].includes(c),
      ),
    ),
    false,
  );
  await page.evaluate(() => {
    window.phase = "Idle";
    window.logsRequested = 1;
  });
  await page.locator("details[open] pre").waitFor({ timeout: 4500 });
  await go("Mining setup");
  await page.getByLabel("Use schedule").check();
  await page.getByLabel("Night start").fill("08:00");
  const apply = page.getByText("Apply schedule");
  assert(await apply.isDisabled());
  await page.getByLabel("Night start").fill("21:15");
  await page.getByLabel("Night load").selectOption("50");
  await apply.click();
  await page.getByText(/Scheduled/).waitFor();
  assert.deepEqual(await page.evaluate(() => window.saved.schedule), {
    enabled: true,
    day: 480,
    night: 1275,
    daylight: 75,
    overnight: 50,
  });
  await check("schedule");
  await page.getByLabel("Mining device").selectOption("cpu");
  await page.getByLabel("CPU threads").selectOption("3");
  await page.waitForFunction(() => window.saved.threads === 3);
  await page
    .getByRole("button", { name: "Start mining", exact: true })
    .waitFor();
  assert(
    await page
      .getByRole("button", { name: "Start mining", exact: true })
      .isEnabled(),
  );
  assert.equal(await page.getByLabel("CPU threads").inputValue(), "3");
  await page.getByTitle("Open account").first().click();
  assert.equal(await page.evaluate(() => window.site), "explorer");
  await check("cpu");
  await go("Dashboard");
  await page.getByText("Ready to mine").waitFor();
  await go("Mining setup");
  await page.getByLabel("Mining device").selectOption("gpu");
  await page
    .locator(".control .model")
    .filter({ hasText: "RTX 4060 Ti" })
    .waitFor({ timeout: 5000 });
  assert.equal(
    await page.getByLabel("GPU", { exact: true }).inputValue(),
    "test",
  );
  assert(
    await page
      .getByRole("button", { name: "Start mining", exact: true })
      .isEnabled(),
  );
  assert.equal(await page.evaluate(() => window.saved.cpu), false);
  assert.equal(
    await page.evaluate(() =>
      window.calls.some((c) => ["start", "stop"].includes(c)),
    ),
    false,
  );
  assert.deepEqual(errors, []);
  console.log("All views, phases and scaled viewport checks passed.");
} finally {
  await browser?.close();
  await new Promise((resolve) => server.httpServer.close(resolve));
}
