// Headless rendering only. The tests have no Tauri process or access to the mining profile.
import { chromium } from "playwright-core";
import { preview } from "vite";
import { mkdir, readFile } from "node:fs/promises";
import assert from "node:assert/strict";

const { version } = JSON.parse(await readFile(new URL("../package.json", import.meta.url), "utf8"));
const defaultPreview = false;

function fixtures(qr) {
  const now = Math.floor(Date.now() / 1000);
  const address =
    "mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed";
  let watched = [];
  const settings = {
    cpu: false,
    devices: { hybrid: false, extra: [], caps: {} },
    threads: 1,
    smart: { enabled: false, active: 50, minutes: 3, margin: 10 },
    week: { enabled: false, days: Array(7).fill(null) },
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
  const macos = location.search === "?macos";
  const linux = location.search === "?linux";
  window.phase = linux || macos ? "Idle" : "Mining";
  if (linux || macos) settings.address = "";
  if (macos) {
    settings.cpu = true;
    settings.gpu = "";
  }
  window.calls = [];
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => 1,
    async invoke(cmd, args) {
      window.calls.push(cmd);
      switch (cmd) {
        case "protect_wallet_screen":
          if (window.failProtection && args.enabled) throw "Unavailable";
          window.protectedView = args.enabled;
          return;
        case "check_updates":
          window.updateRequest = args;
          return args.preview ? {tag:"v1.0.3-rc.1",notes:"Candidate changes"} : null;
        case "download_update":
          args.progress.onmessage([2621440,5242880]);
          if (window.holdDownload) await new Promise(resolve => {window.finishDownload = resolve;});
          if (window.badSignature) throw "Bad signature";
          return [5242880, "Fixture notes"];
        case "install_update":
          if (linux || macos) throw "Installation cancelled.";
          throw "Unexpected installation";
        case "save_tray":
          settings.tray = args.enabled;
          window.menuBar = args.enabled;
          window.saved = structuredClone(settings);
          return;
        case "preferences":
          return (
            window.notificationPrefs ?? {
              incoming: false,
              finalized: false,
              failed: false,
              block: false,
              stop: false,
              disconnected: false,
              network: true,
              hideAmounts: true,
            }
          );
        case "save_notifications":
          window.notificationPrefs = structuredClone(args.settings);
          return;
        case "test_notification":
          if (window.noAlerts) throw "Notification service unavailable.";
          window.notificationTest = true;
          return window.testBanners ?? null;
        case "notification_privacy":
          window.notificationPrivacy = args.enabled;
          return;
        case "snapshot": {
          const phase = window.phase;
          const syncing = phase === "Synchronizing";
          const mining = phase === "Mining";
          const active = !["Idle", "Error", "Recovering"].includes(phase);
          return {
            networkNotices: {checked: now, failed: false, latest: ["Mainnet fixture notice"], delivery_failed: false},
            trayAvailable: macos
              ? !window.trayMissing
              : !linux || !!window.trayReady,
            walletEpoch: window.walletEpoch || 0,
            capacity: 8,
            workload: settings.load,
            scheduled: settings.schedule.enabled,
            consoleRequest: window.logsRequested || 0,
            devices: settings.cpu
              ? []
              : macos
                ? [
                    {
                      ...device,
                      name: "Apple GPU · Metal",
                      uuid: "apple-metal",
                      compute: "Metal",
                      temp:
                        window.metalTemp === undefined ? 56 : window.metalTemp,
                      watts: null,
                      usage: mining ? 37 : null,
                      used: mining ? 1536 : null,
                      total: null,
                    },
                  ]
                : window.two
                  ? [
                      device,
                      {
                        ...device,
                        name: "NVIDIA GeForce RTX 4070",
                        index: 1,
                        uuid: "second",
                        temp: 61,
                        watts: 115,
                      },
                    ]
                  : [device],
            live: {
              phase,
              workers: mining
                ? [
                    ...(settings.devices.hybrid || settings.cpu
                      ? [
                          {
                            id: "cpu",
                            load: settings.threads,
                            pid: 10936,
                            rate: 12000000,
                          },
                        ]
                      : []),
                    ...(settings.cpu
                      ? []
                      : [
                          {
                            id: macos ? "apple-metal" : "test",
                            pid: 33308,
                            load: macos
                              ? settings.smart.enabled
                                ? Math.min(settings.load, settings.smart.active)
                                : settings.load
                              : settings.smart.enabled
                                ? 25
                                : 75,
                            reason: settings.smart.enabled
                              ? macos
                                ? "Mac in use"
                                : "PC in use"
                              : null,
                            rate: 1840061234,
                          },
                          ...settings.devices.extra.map((id) => ({
                            id,
                            pid: 33309,
                            load: 25,
                            reason: "PC in use",
                            rate: 2100000000,
                          })),
                        ]),
                  ]
                : [],
              smart:
                settings.smart.enabled && mining && !settings.cpu
                  ? { load: 25, reason: "PC in use" }
                  : null,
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
              rate: mining
                ? 1840061234 +
                  (settings.devices.hybrid ? 12000000 : 0) +
                  settings.devices.extra.length * 2100000000
                : phase === "Starting"
                  ? 0
                  : null,
              height: active
                ? syncing
                  ? 175184 + Math.round(performance.now() * 0.226)
                  : 398490
                : null,
              target: active ? 398491 : null,
              peers: active ? 8 : null,
              node: active ? 10936 : null,
              cuda: mining && !macos ? 33308 : null,
              logs: [
                [now - 7, "Node  Imported block #398490"],
                ...(macos
                  ? mining && !settings.cpu
                    ? [
                        [
                          now - 2,
                          "Metal  MFC_METAL_HASHRATE load=" +
                            settings.load +
                            " hps=1840061234",
                        ],
                      ]
                    : []
                  : [
                      [
                        now - 2,
                        "CUDA  MFC_CUDA_HASHRATE load=75 hps=1840061234",
                      ],
                    ]),
              ],
              error:
                phase === "Error"
                  ? "CUDA worker exited. Check your driver and console."
                  : null,
            },
          };
        }
        case "wallet_contacts": {
          window.contacts ??= [];
          if (args.action === "add")
            window.contacts.push({ address: args.address, name: args.name });
          if (args.action === "rename")
            window.contacts.find((c) => c.address === args.address).name =
              args.name;
          if (args.action === "remove")
            window.contacts = window.contacts.filter(
              (c) => c.address !== args.address,
            );
          return structuredClone(window.contacts);
        }
        case "transfer_status":
          return window.lastTransfer ?? null;
        case "review_transfer":
          if (args.from !== address || args.to === address)
            throw "Choose a different recipient.";
          if (args.maximum)
            return {
              amount: "12327402.378956025",
              fee: "1500000000",
              remaining: "1000000000",
            };
          if (!["0.000000000001", "1.2"].includes(args.amountText))
            throw "Unexpected amount.";
          window.txPreview = {
            from: args.from,
            to: args.to,
            amount: args.amountText === "1.2" ? "1200000000000" : "1",
            fee: "1500000000",
            total: args.amountText === "1.2" ? "1201500000000" : "1500000001",
            remaining: (
              12327402381456025000n -
              (args.amountText === "1.2" ? 1201500000000n : 1500000001n)
            ).toString(),
            reserve: "1000000000",
            token: "fixture",
          };
          return window.txPreview;
        case "cancel_transfer":
          window.cancelledToken = args.token;
          return;
        case "confirm_transfer":
          if (args.token !== "fixture" || args.password !== "fixture password")
            throw "Review again.";
          window.lastTransfer = {
            ...window.txPreview,
            status: "Pending",
            hash: "0x" + "1".repeat(64),
            block: null,
            paid: null,
          };
          return window.lastTransfer;
        case "local_accounts":
          return window.localCreated || sessionStorage.getItem("fixtureLocal") ? [address] : [];
        case "new_phrase":
          return "abandon ".repeat(11) + "about";
        case "preview_phrase":
          return address;
        case "save_local_account":
          if (args.phrase !== "abandon ".repeat(11) + "about")
            throw Error("Wrong backup");
          window.localCreated = true;
          return args.expected;
        case "change_local_password":
          if (
            args.current !== "fixture password" ||
            args.address !== address ||
            args.newPassword !== "new fixture password"
          )
            throw "Wrong input";
          return;
        case "export_backup":
          if (
            args.account !== address ||
            args.password !==
              (macos ? "fixture password" : "new fixture password") ||
            args.backupPassword !== "portable fixture password"
          )
            throw "Invalid export.";
          return true;
        case "choose_backup":
          if (window.simulatePicker) {
            window.dispatchEvent(new Event("blur"));
            await new Promise((resolve) => (window.closePicker = resolve));
            window.dispatchEvent(new Event("focus"));
          }
          return "fake-file";
        case "forget_backup":
          window.forgottenBackup = args.token;
          return;
        case "inspect_backup":
          if (
            args.token !== "fake-file" ||
            args.password !== "portable fixture password"
          )
            throw "Wrong backup password or damaged file.";
          return window.restoreAddress ?? address;
        case "restore_backup":
          if (
            args.token !== "fake-file" ||
            args.expected !== window.restoreAddress ||
            args.password !== "portable fixture password" ||
            args.localPassword !== "restored fixture password"
          )
            throw "Invalid import.";
          return;
        case "check_local_account":
          if (args.password !== "fixture password")
            throw Error("Wrong password");
          return;
        case "watch_accounts":
          if (args.action === "add") watched = [...watched, args.address];
          if (args.action === "remove")
            watched = watched.filter((a) => a !== args.address);
          return watched;
        case "receive_qr":
          return args.address === address ? qr : [];
        case "wallet_activity":
          return {
            address: args.topic,
            total: "12329402381456025000",
            reserved: "2000000000000",
            available: "12327402381456025000",
            events: ["In", "Out", "In"].map((direction, i) => ({
              direction,
              kind: i === 2 ? "deposit" : "transfer",
              amount: ["12500000000000", "2000000000000", "1000000000000"][i],
              status: i === 0 ? "pending" : "finalized",
              block: 398454 - 50 * i,
              time: new Date((now - 6000 * i) * 1000).toISOString(),
            })),
          };
        case "export_analytics":
          window.csvArgs = args;
          return "MyMFC-test.csv";
        case "local_analytics":
          return {
            step: 600,
            energy: Array.from({ length: 24 }, (_, i) => ({
              at: now - (24 - i) * 600,
              mode: "Hybrid",
              seconds: 25,
              cpu: 750,
              gpu: 2750 + 250 * Math.sin((i * Math.PI) / 4),
              hashes: 76000000000,
            })),
            sessions: [
              "CPU · 1 threads + GPU 0",
              "GPU 0",
              "CPU · 1 threads",
            ].map((device, i) => ({
              device,
              start: now - 3600 * (i + 1),
              count: 100,
              min: [2900, 2800, 13][i] * 1e6,
              avg: [3040, 2929, 15][i] * 1e6,
              max: [3200, 3150, 17][i] * 1e6,
              peak: i === 2 ? null : 58,
              gpu: i === 2 ? null : 110,
              active: 600,
              work: [3040, 2929, 15][i] * 1e6 * 600,
              covered: 0,
              seconds: i === 0 ? 600 : null,
              package: i === 0 ? 18000 : null,
              graphics: i === 0 ? 66000 : null,
              hashes: i === 0 ? 1824000000000 : null,
              blocks: 0,
            })),
          };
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
        case "update_ready":
          if (!window.calls.includes("snapshot")) throw Error("Premature acknowledgement");
          return;
        case "configuration":
          return {
            updateStatus: sessionStorage.getItem("updateFixture"),
            macos,
            root: linux || macos ? "/test/profile" : "C:/Test/MyMFC",
            settings,
            linux,
          };
        case "public_data":
          return (
            network[args.topic] ??
            Array.from({ length: Number(args.topic) * 3 }, (_, i) => ({
              hashrate: Math.round(points[i % points.length].hashrate * 250),
              at: new Date(
                (now - (Number(args.topic) * 3 - 1 - i) * 8 * 3600) * 1000,
              )
                .toISOString()
                .slice(0, 16),
              difficulty: String(
                Math.round(
                  3026889907993 +
                    i * 220000000 +
                    Math.sin(i * 0.13) * 3e10 +
                    Math.sin(i * 0.71) * 7e9,
                ),
              ),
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
    channel: process.platform === "darwin" ? "chrome" : "msedge",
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
  await page.addInitScript(
    fixtures,
    (await readFile("tests/wallet-qr.txt", "utf8")).trim().split(/\r?\n/),
  );
  await page.goto(server.resolvedUrls.local[0] + "?linux");
  await page.getByRole("heading", {name: "Welcome to MyMFC"}).waitFor({timeout:5000});
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({path: output + "/Welcome.png"});
  assert.deepEqual(await page.evaluate(() => window.updateRequest), {preview:defaultPreview,notify:true});
  assert.equal(await page.evaluate(() => window.calls.includes("download_update")), false);
  const nav = page.getByRole("navigation");
  const feature = name => page.locator(".featurePicker").getByRole("checkbox", {name,exact:true});
  const setting = () => nav.getByRole("button", {name:"Settings"}).click();
  const selectWalletOnly = async () => {
    for (const name of ["Mining", "Network overview", "Miners", "Blocks"])
      await feature(name).uncheck();
  };
  assert.equal(await page.getByRole("button", {name: /Wallet only|Show all/}).count(), 0);
  await page.getByText("Choose what you want to use MyMFC for. You can change this later in Settings → Appearance.", {exact:true}).waitFor({timeout:3000});
  await selectWalletOnly();
  await feature("Wallet").uncheck();
  assert(await page.getByRole("button",{name:"Continue"}).isDisabled());
  await feature("Wallet").check();
  await page.getByRole("button",{name:"Continue"}).click();
  await page.getByText("No wallets yet").waitFor({timeout:5000});
  assert.equal(await nav.getByRole("button").count(),4);
  assert.equal(await page.getByText("Mining controls →").count(),0);
  await page.reload();
  await page.getByText("No wallets yet").waitFor({timeout:5000});
  await setting();
  await feature("Blocks").check();
  await feature("Wallet").uncheck();
  await page.getByLabel("Start page").selectOption("blocks");
  await page.getByText("Save layout",{exact:true}).click();
  await page.reload();
  await nav.getByRole("button",{name:"Blocks"}).waitFor({timeout:5000});
  assert.equal(await nav.getByRole("button").count(),2);
  assert.equal(await page.locator("aside.control").count(),0);
  assert.equal(await page.evaluate(() => window.calls.includes("local_accounts")),false);
  await setting();
  await page.getByRole("button", { name: "Feedback" }).click();
  await page.waitForFunction(() => window.site === "feedback", null, { timeout: 3000 });
  for (const name of ["Wallet", "Mining", "Network overview", "Miners"])
    await feature(name).check();
  await page.getByLabel("Start page").selectOption("default");
  await page.getByText("Save layout",{exact:true}).click();
  await nav.getByRole("button",{name:"Overview"}).waitFor({timeout:3000});
  assert.equal(await page.evaluate(() => window.calls.some(c => ["start","stop"].includes(c))), false);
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
  await page.evaluate(() => {
    window.failProtection = true;
  });
  await go("My wallet");
  await page
    .getByText(/capture protection unavailable/)
    .waitFor({ timeout: 3000 });
  assert.equal(await page.locator(".walletAside code").count(), 0);
  await page.evaluate(() => {
    window.failProtection = false;
  });
  await page.getByRole("button", { name: "Retry", exact: true }).click();
  await page.getByText("No wallets yet").waitFor({ timeout: 4000 });
  assert.equal(await page.locator(".walletBalance").count(), 0);
  await page.getByRole("button", { name: "Watch address" }).click();
  await page
    .getByLabel("Public wallet address")
    .fill("mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed");
  await page.getByRole("button", { name: "Add address" }).click();
  await page.locator(".walletAside code").waitFor({ timeout: 4000 });
  await go("My wallet");
  await page.getByText("Hide balance").click();
  assert.equal(
    await page.locator(".walletBalance strong").first().innerText(),
    "••••",
  );
  await page.getByText("Show balance").click();
  await page.locator(".walletAside code").waitFor({ timeout: 4000 });
  await page.getByRole("button", { name: "Receive", exact: true }).click();
  await page
    .getByRole("img", { name: "Mainnet receive QR" })
    .waitFor({ timeout: 4000 });
  await page.getByText("−2", { exact: true }).waitFor({ timeout: 4000 });
  await page.getByTitle("Privacy mode").click();
  assert.equal(await page.locator(".receiveQR").count(), 0);
  assert.equal(await page.locator(".walletInfo code").count(), 0);
  await page.getByTitle("Privacy mode").click();
  await go("Manage");
  await page.getByRole("button", { name: "Watch address" }).click();
  const field = page.getByLabel("Public wallet address");
  await field.fill("invalid seed phrase");
  assert(await page.getByRole("button", { name: "Add address" }).isDisabled());
  const other =
    "mfcx1qrvp8mw58j3xeaupaxueed74uzqdpa90qnqzjfanl3ht0ltq2dfx2hf4vcr";
  await field.fill(other);
  await page.getByRole("button", { name: "Add address" }).click();
  await page
    .getByRole("button", { name: "Use for mining" })
    .waitFor({ timeout: 3000 });
  assert(
    await page.getByRole("button", { name: "Use for mining" }).isDisabled(),
  );
  await page.getByRole("button", { name: "Remove", exact: true }).click();
  await page.getByRole("button", { name: "Remove address" }).click();
  await page
    .locator(".walletInfo code")
    .filter({ hasText: /mfcx1qr0/ })
    .waitFor({ timeout: 3000 });
  const walletButton = (name) =>
    page.getByRole("button", { name, exact: true });
  assert.equal(await walletButton("Send").count(), 0);
  await walletButton("Create account").click();
  await walletButton("Generate 12 words").click();
  await page.locator(".localAccount li").last().waitFor({ timeout: 4000 });
  assert.equal(await page.locator(".localAccount li").count(), 12);
  await walletButton("I wrote them down").click();
  assert.equal(await page.locator(".localAccount li").count(), 0);
  const recovery = "abandon ".repeat(11) + "about";
  await page.getByLabel("Re-enter all 12 words").fill(recovery);
  await page.getByLabel("New local password").fill("fixture password");
  await page.getByLabel("Repeat password").fill("wrong");
  await walletButton("Encrypt and save").click();
  await page.getByText("Passwords do not match.").waitFor({ timeout: 3000 });
  await page.getByLabel("Repeat password").fill("fixture password");
  await walletButton("Encrypt and save").click();
  await go("Manage");
  await page
    .getByText("No backup recorded on this device.")
    .waitFor({ timeout: 3000 });
  await walletButton("Verify password").click();
  await page.getByLabel("Local password").fill("fixture password");
  await walletButton("Check password").click();
  await walletButton("Done").click();
  await walletButton("Change password").click();
  await page.getByLabel("Current password").fill("fixture password");
  await page.getByLabel("New local password").fill("fixture password");
  await page.getByLabel("Repeat password").fill("fixture password");
  await walletButton("Save password").click();
  await page
    .getByText("Choose a different password.")
    .waitFor({ timeout: 3000 });
  await page.getByLabel("New local password").fill("new fixture password");
  await page.getByLabel("Repeat password").fill("new fixture password");
  await walletButton("Save password").click();
  await page.getByText(/Password changed/).waitFor({ timeout: 3000 });
  await walletButton("Done").click();
  await walletButton("Back up wallet").click();
  await page
    .getByLabel("Local password", { exact: true })
    .fill("new fixture password");
  await page
    .getByLabel("New backup password")
    .fill("portable fixture password");
  await page.getByLabel("Repeat password").fill("wrong");
  await walletButton("Save backup").click();
  await page.getByText("Passwords do not match.").waitFor({ timeout: 3000 });
  await page.getByLabel("Repeat password").fill("portable fixture password");
  await walletButton("Save backup").click();
  await page.getByText(/Backup saved and verified/).waitFor({ timeout: 3000 });
  await walletButton("Done").click();
  assert.equal(
    await page.getByText("No backup recorded on this device.").count(),
    0,
  );
  await walletButton("Restore from backup").click();
  await walletButton("Choose file").click();
  await page.getByLabel("Backup password").fill("incorrect fixture");
  await walletButton("Verify backup").click();
  await page.getByText(/Wrong backup password/).waitFor({ timeout: 3000 });
  await walletButton("Choose file").click();
  await page.getByLabel("Backup password").fill("portable fixture password");
  await walletButton("Verify backup").click();
  await page
    .getByText(/Already stored on this computer/)
    .waitFor({ timeout: 3000 });
  assert.equal(await walletButton("Restore account").count(), 0);
  await walletButton("Done").click();
  await page.evaluate((a) => {
    window.restoreAddress = a;
  }, other);
  await walletButton("Restore from backup").click();
  await walletButton("Choose file").click();
  await page.getByLabel("Backup password").fill("portable fixture password");
  await walletButton("Verify backup").click();
  await page.getByLabel("New local password").fill("restored fixture password");
  await page.getByLabel("Repeat password").fill("restored fixture password");
  await check("Restore backup");
  await capture("RestoreBackup");
  await walletButton("Restore account").click();
  await page
    .getByRole("heading", { name: "My wallet", exact: true })
    .waitFor({ timeout: 4000 });
  assert.equal(await page.getByLabel("Wallet address").inputValue(), other);
  await page.getByLabel("Wallet address").selectOption({ index: 0 });
  await go("Manage");
  const unlockView = async () => {
    await walletButton("Unlock view").waitFor({ timeout: 4000 });
    assert.equal(
      await page.locator(".walletAside code, .walletBalance, .receipt").count(),
      0,
    );
    await page.getByLabel("Local password").fill("fixture password");
    await walletButton("Unlock view").click();
    await walletButton("Lock now").waitFor({ timeout: 3000 });
  };
  await unlockView();
  await walletButton("Rename").click();
  await page.getByLabel("Wallet name").fill("Mining wallet");
  await walletButton("Save name").click();
  await check("Manage");
  await capture("WalletManage");
  await go("My wallet");
  assert.match(
    await page
      .getByLabel("Wallet address")
      .locator("option:checked")
      .innerText(),
    /Mining wallet/,
  );
  await capture("WalletHome");
  await walletButton("Lock now").click();
  await page.getByLabel("Local password").fill("invalid fixture");
  await walletButton("Unlock view").click();
  await page
    .getByText(/Could not verify this wallet/)
    .waitFor({ timeout: 3000 });
  await capture("Locked");
  await unlockView();
  const minimizeUnlocked = async () => {
    const reads = await page.evaluate(() => {
      window.walletEpoch = (window.walletEpoch || 0) + 1;
      return window.calls.filter((cmd) => cmd === "local_accounts").length;
    });
    await page.waitForFunction(
      (n) => window.calls.filter((cmd) => cmd === "local_accounts").length > n,
      reads, { timeout: 5000 },
    );
    await walletButton("Lock now").waitFor({ timeout: 3000 });
  };
  await minimizeUnlocked();
  const idleFor = async (minutes) => {
    await page.evaluate((m) => {
      const original = Date.now;
      Date.now = () => original() + m * 60000;
      window.dispatchEvent(new Event("focus"));
      Date.now = original;
      window.dispatchEvent(new Event("focus"));
    }, minutes);
  };
  await idleFor(60);
  await minimizeUnlocked();
  const idle = page.getByLabel("Lock wallet after inactivity");
  const minutes = page.getByLabel("Inactivity (minutes)");
  const startup = page.getByLabel("Require wallet password on startup");
  await go("Settings");
  assert.equal(await idle.isChecked(), false);
  assert.equal(await startup.isChecked(), false);
  await idle.check();
  for (const invalid of ["0", "1441", "1.5"]) {
    await minutes.fill(invalid);
    await page.getByText(/Enter a whole number/).waitFor({timeout: 2000});
    await minutes.blur();
    assert.equal(await minutes.inputValue(), "5");
  }
  await minutes.fill("12");
  await go("My wallet");
  await unlockView();
  await idleFor(11);
  await minimizeUnlocked();
  await idleFor(12);
  await unlockView();
  await go("Settings");
  assert.equal(await minutes.inputValue(), "12");
  await idle.uncheck();
  await go("My wallet");
  await unlockView();
  await page.getByTitle("Privacy mode").click();
  await page.getByTitle("Privacy mode").click();
  await unlockView();
  await walletButton("Mining controls →").click();
  await page
    .getByRole("heading", { name: "Mining control", exact: true })
    .waitFor({ timeout: 3000 });
  await walletButton("Wallet details →").click();
  const filters = page.getByRole("group", { name: "Activity filters" });
  const rows = page.locator(".walletActivity li");
  await filters.getByText("Incoming").click();
  assert.equal(await rows.count(), 2);
  await page.getByLabel("Activity status").selectOption("pending");
  assert.equal(await rows.count(), 1);
  assert.match(await rows.innerText(), /Received/);
  await filters.getByText("Outgoing").click();
  await walletButton("Clear filters").click();
  assert.equal(await rows.count(), 3);
  await filters.getByText("Outgoing").click();
  assert.match(await rows.innerText(), /Sent/);
  await filters.getByRole("button", { name: "All", exact: true }).click();
  await go("Contacts");
  await walletButton("Add contact").click();
  await page.getByLabel("Contact name").fill("Hardware wallet");
  await page.getByLabel("Mainnet address", { exact: true }).fill(other);
  await walletButton("Save contact").click();
  await walletButton("Rename").click();
  await page.getByLabel("Contact name").fill("Savings");
  await walletButton("Save contact").click();
  await page.getByLabel("Search contacts").fill("unmatched");
  await page.getByText("No matching contacts.").waitFor({ timeout: 2500 });
  await page.getByLabel("Search contacts").fill("");
  assert.equal(
    await page.locator(".walletAside .pair b").last().innerText(),
    "1",
  );
  await capture("WalletContacts");
  await walletButton("Send").click();
  assert.equal(await page.getByLabel("Recipient address").inputValue(), other);
  await walletButton("MAX").click();
  await page.getByText(/Remaining · 0.001 MFC/).waitFor({ timeout: 3000 });
  assert.equal(
    await page.getByLabel("Amount in MFC").inputValue(),
    "12327402.378956025",
  );
  assert.equal(
    await page.evaluate(() => window.calls.includes("confirm_transfer")),
    false,
  );
  await capture("WalletMax");
  await page.getByLabel("Saved contact").selectOption("");
  assert.equal(await page.getByLabel("Amount in MFC").inputValue(), "");
  await page.getByLabel("Saved contact").selectOption(other);
  await walletButton("Smallest unit").click();
  assert.equal(
    await page.getByLabel("Amount in MFC").inputValue(),
    "0.000000000001",
  );
  await walletButton("Review transfer").click();
  await page
    .getByText("0.001500000001 MFC", { exact: true })
    .waitFor({ timeout: 4000 });
  await page.getByText(/estimated fee exceeds/).waitFor({ timeout: 4000 });
  await walletButton("Edit").click();
  await page.waitForFunction(() => window.cancelledToken === "fixture");
  await page.evaluate(() => {
    window.cancelledToken = "";
  });
  await page.getByLabel("Amount in MFC").fill("1.2");
  await walletButton("Review transfer").click();
  await page
    .getByText("1.2015 MFC", { exact: true })
    .waitFor({ timeout: 4000 });
  await walletButton("Confirm and send").scrollIntoViewIfNeeded();
  await check("Transfer review");
  await capture("Transfer");
  await page.setViewportSize({ width: 800, height: 580 });
  await check("Transfer narrow");
  await page.setViewportSize({ width: 1216, height: 814 });
  await walletButton("Cancel").click();
  await page.waitForFunction(() => window.cancelledToken === "fixture");
  assert.equal(
    await page.evaluate(() => window.calls.includes("confirm_transfer")),
    false,
  );
  await walletButton("Send").click();
  await walletButton("Review transfer").click();
  await page.getByLabel("Local password").fill("fixture password");
  await walletButton("Confirm and send").click();
  await page.getByText(/Waiting for finality/).waitFor({ timeout: 3000 });
  assert.equal(await walletButton("Send").count(), 0);
  assert.equal(
    await page.evaluate(
      () => window.calls.filter((x) => x === "confirm_transfer").length,
    ),
    1,
  );
  await page.evaluate(() =>
    Object.assign(window.lastTransfer, {
      status: "Finalized",
      paid: "1500000000",
      block: 398490,
    }),
  );
  await go("Manage");
  await walletButton("Verify password").click();
  await walletButton("Cancel").click();
  await go("My wallet");
  await page
    .getByText("Finalized · #398,490", { exact: true })
    .waitFor({ timeout: 3000 });
  await walletButton("Copy transaction hash").waitFor({ timeout: 3000 });
  await page.getByText("Paid fee · 0.0015 MFC").waitFor({ timeout: 3000 });
  await go("Contacts");
  await walletButton("Remove").click();
  await walletButton("Confirm removal").click();
  await page.getByText("No contacts yet.").waitFor({ timeout: 3000 });
  await go("Manage");
  await walletButton("Restore from phrase").click();
  await page.getByLabel("English recovery phrase").fill(recovery);
  await walletButton("Preview address").click();
  await page.getByLabel("New local password").waitFor({ timeout: 3000 });
  await walletButton("Cancel").click();
  await walletButton("Create account").click();
  await page.evaluate(() => window.dispatchEvent(new Event("blur")));
  await walletButton("Create account").waitFor({ timeout: 3000 });
  await go("Analytics");
  await page.waitForFunction(() => window.protectedView === false);
  await page.getByText("Average by mode").waitFor({ timeout: 5000 });
  await page.getByRole("button", { name: "Energy", exact: true }).click();
  await page.getByText("140.0 W", { exact: true }).waitFor({ timeout: 3000 });
  await page.getByLabel("Price per kWh in your currency").fill("0.25");
  await page.getByText("0.006", { exact: true }).waitFor({ timeout: 3000 });
  await page.getByLabel("Energy chart metric").waitFor({ timeout: 5000 });
  await capture("Energy");
  await page.getByLabel("Energy chart metric").selectOption("Energy");
  await page.getByText("Energy per interval").waitFor({ timeout: 3000 });
  await page.getByLabel("Energy chart metric").selectOption("Efficiency");
  await page.getByText("Mining efficiency").waitFor({ timeout: 3000 });
  await capture("Efficiency");
  await check("Efficiency");
  await page.locator(".trend .plot").hover();
  await page
    .locator(".recharts-tooltip-wrapper")
    .getByText(/s measured/)
    .first()
    .waitFor({ timeout: 4000 });
  await page.setViewportSize({ width: 800, height: 580 });
  await page.waitForFunction(
    () => {
      const plot = document.querySelector(".trend .plot");
      const svg = plot?.querySelector("svg");
      return svg && svg.getBoundingClientRect().width <= plot.clientWidth + 1;
    },
    undefined,
    { timeout: 4000 },
  );
  await page.locator(".trend .plot").hover();
  await capture("Efficiency-narrow");
  await check("Efficiency narrow");
  await page.setViewportSize({ width: 1216, height: 814 });
  await page.getByRole("button", { name: "Difficulty", exact: true }).click();
  await page
    .getByText("Network difficulty", { exact: true })
    .waitFor({ timeout: 5000 });
  await page.getByLabel("Difficulty period").selectOption("90");
  await page.getByText("Recent intervals").waitFor({ timeout: 5000 });
  await capture("Difficulty");
  await check("Difficulty");
  await page.setViewportSize({ width: 800, height: 580 });
  await page.getByLabel("Difficulty period").selectOption("30");
  await page.getByText("Recent intervals").waitFor({ timeout: 5000 });
  await check("Difficulty narrow");
  await page.setViewportSize({ width: 1216, height: 814 });
  await page.getByRole("button", { name: "Energy", exact: true }).click();
  await page.getByLabel("Mining mode filter").selectOption("CPU");
  await page.getByText(/No paired energy/).waitFor({ timeout: 3000 });
  await page.getByRole("button", { name: "Probability", exact: true }).click();
  await page
    .getByText("Chance of at least one block")
    .waitFor({ timeout: 4000 });
  await page.getByLabel("Time window").selectOption("30d");
  await page.getByText("Mining luck").waitFor({ timeout: 3000 });
  await page.getByText("0.003", { exact: true }).waitFor({ timeout: 3000 });
  await check("probability");
  await capture("Probability");
  await page.getByRole("button", { name: "Export CSV" }).click();
  await page.getByText(/Saved to Downloads/).waitFor({ timeout: 3000 });
  assert.deepEqual(await page.evaluate(() => window.csvArgs), {
    period: "30d",
    filter: "CPU",
  });
  await check("export");
  await page.getByLabel("Mining mode filter").selectOption("Hybrid");
  assert.equal(await page.getByText(/Saved to Downloads/).count(), 0);
  await go("Dashboard");
  const pages = [
    "Dashboard",
    "Mining setup",
    "Hardware",
    "Analytics",
    "History",
    "My wallet",
    "Contacts",
    "Manage",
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
  assert.equal(await page.getByLabel("Update channel").inputValue(), "Stable");
  await page.getByLabel("Update channel").selectOption("Preview");
  await page.getByRole("button", { name: "Check now", exact: true }).click();
  await page.getByText("Available · v1.0.3-rc.1").waitFor({ timeout: 3000 });
  await page.evaluate(() => (window.badSignature = true));
  await page.getByText("Download and verify").click();
  await page
    .getByText(/signature verification failed/)
    .waitFor({ timeout: 3000 });
  assert.equal(await page.getByText("Install and restart").count(), 0);
  await page.evaluate(() => (window.badSignature = false));
  await page.getByText("Download and verify").click();
  await page.getByText(/Signature verified/).waitFor({ timeout: 3000 });
  assert.equal(await page.getByText("Install and restart").isDisabled(), true);
  await page.getByLabel("Update channel").selectOption("Stable");
  await page.getByRole("button", { name: "Check now", exact: true }).click();
  await page
    .getByText("No newer release on this channel.")
    .waitFor({ timeout: 3000 });
  await page.getByLabel("Check GitHub at startup").check();
  await page.getByRole("button", { name: "View releases" }).click();
  assert.equal(await page.evaluate(() => window.site), "releases");
  await page.getByLabel("Check GitHub at startup").uncheck();
  const alerts = page.locator(".notificationPanel");
  const toggles = alerts.getByRole("checkbox");
  await toggles.last().waitFor();
  assert.equal(await toggles.count(), 8);
  assert.equal(await toggles.last().isChecked(), true);
  const networkToggle = alerts.getByLabel("Important Mainnet alerts");
  assert.equal(await networkToggle.isChecked(), true);
  await alerts.getByText("Mainnet fixture notice").waitFor({timeout:3000});
  await alerts.getByText("View official alerts").click();
  await page.waitForFunction(() => window.site === "network-alerts", null, {timeout:3000});
  await networkToggle.uncheck();
  await page.waitForFunction(() => window.notificationPrefs.network === false);
  for (let i = 0; i < 6; i++) await toggles.nth(i).check();
  await toggles.last().uncheck();
  await alerts.getByText("Send test").click();
  await alerts.getByText(/Test sent to Windows/).waitFor();
  assert.equal(await page.evaluate(() => window.notificationTest), true);
  await page.getByTitle("Privacy mode").click();
  await alerts.getByText(/New alerts always hide amounts/).waitFor();
  assert.equal(await page.evaluate(() => window.notificationPrivacy), true);
  await page.getByTitle("Privacy mode").click();
  await go("Dashboard");
  await go("Settings");
  await toggles.last().waitFor();
  assert.equal(await alerts.locator("input:checked").count(), 6);
  assert.equal(await toggles.last().isChecked(), false);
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
      const feedback = await page.getByRole("button", {name:"Feedback"}).boundingBox();
      assert(feedback && feedback.y >= 0 && feedback.y + feedback.height <= viewport.height);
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
  await go("My wallet");
  await go("Manage");
  await page.getByRole("button", { name: "Watch address" }).click();
  await field.fill(other);
  await page.getByRole("button", { name: "Add address" }).click();
  await page.getByRole("button", { name: "Use for mining" }).click();
  await page.getByRole("button", { name: "Confirm payout" }).click();
  await page.waitForFunction((a) => window.saved?.address === a, other, {
    timeout: 4000,
  });
  await go("Mining setup");
  await page.getByLabel("Stop at temperature").selectOption("75");
  await page.waitForFunction(() => window.saved.limit === 75);
  await page.getByLabel("Network refresh").selectOption("60");
  await page.waitForFunction(() => window.saved.refresh === 60);
  await page.getByLabel(/Keep running in the tray/).check();
  await page.waitForFunction(() => window.saved.tray === true);
  await go("Settings");
  assert.equal(await page.getByText("Mining preferences").count(), 0);
  await go("Mining setup");
  await page.getByLabel("Adapt GPU workload").check();
  await page.getByRole("button", { name: "Silent", exact: true }).click();
  await page.getByText("Apply Smart Mining").click();
  await page.waitForFunction(() => window.saved?.smart?.enabled);
  assert.deepEqual(await page.evaluate(() => window.saved.smart), {
    enabled: true,
    active: 25,
    minutes: 5,
    margin: 15,
  });
  await page.evaluate(() => (window.phase = "Mining"));
  await page.getByText("PC in use", { exact: true }).waitFor({ timeout: 4000 });
  await page.setViewportSize({ width: 1216, height: 814 });
  await page.locator("main").evaluate((el) => (el.scrollTop = el.scrollHeight));
  await capture("Smart-Mining");
  await check("smart settings");
  await page.setViewportSize({ width: 800, height: 580 });
  await check("smart narrow");
  await page.evaluate(() => (window.phase = "Idle"));
  await page.waitForFunction(
    () => document.querySelector(".phase")?.textContent === "Idle",
  );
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
  const schedule = page.locator(".weeklyPanel");
  const pick = async (name) =>
    schedule.getByRole("button", { name, exact: true }).click();
  await pick("Weekly");
  await pick("Mon");
  await page.getByLabel("Day load").selectOption("50");
  await pick("Mon–Fri");
  await pick("Sat");
  await page.getByLabel("Manual load on Sat").check();
  await pick("Sat–Sun");
  await pick("Sun");
  assert(await page.getByLabel("Manual load on Sun").isChecked());
  await pick("Reset day");
  await page.getByLabel("Night start").fill("08:00");
  await pick("Tue");
  assert(await apply.isDisabled());
  await pick("Sun");
  await pick("Reset day");
  await pick("Mon");
  await apply.click();
  await page.waitForFunction(() => window.saved.week.enabled);
  const days = await page.evaluate(() => window.saved.week.days);
  assert(days.slice(0, 5).every((d) => d.daylight === 50));
  assert.equal(days[5].enabled, false);
  assert.equal(days[6], null);
  await check("weekly narrow");
  await page.setViewportSize({ width: 1366, height: 850 });
  await schedule.evaluate((el) => el.scrollIntoView({ block: "center" }));
  await page.locator(".toast").waitFor({ state: "hidden", timeout: 6000 });
  await capture("Weekly");
  await check("weekly");
  await go("Dashboard");
  await go("Mining setup");
  await pick("Sat");
  assert(await page.getByLabel("Manual load on Sat").isChecked());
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
  assert.equal(await page.locator(".smartMining").count(), 0);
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
  assert(await page.getByLabel("Adapt GPU workload").isChecked());
  await page.getByLabel("Start cooling at").selectOption("12");
  await page.getByText("Custom", { exact: true }).waitFor({ timeout: 2000 });
  await page.getByText("Apply Smart Mining").click();
  await page.waitForFunction(() => window.saved.smart.margin === 12);
  assert(await page.evaluate(() => window.saved.schedule.enabled));
  await page.getByLabel("Mining device").selectOption("hybrid");
  await page.waitForFunction(() => window.saved.devices.hybrid);
  assert.equal(await page.getByLabel("CPU threads").inputValue(), "3");
  await page.evaluate(() => (window.two = true));
  const second = page.getByLabel("Include GPU 1");
  await second.check({ timeout: 4500 });
  await page.getByLabel("GPU 1 limit").selectOption("50");
  await page.waitForFunction(() => window.saved.devices.caps.second === 50);
  await page.evaluate(() => (window.two = false));
  await page
    .getByText(/Unavailable/)
    .first()
    .waitFor({ timeout: 4000 });
  assert.equal(
    await page
      .getByRole("button", { name: "Start mining", exact: true })
      .count(),
    0,
  );
  await page.evaluate(() => {
    window.two = true;
    window.phase = "Mining";
  });
  await page
    .locator(".breakdown")
    .getByText("2.10 GH/s")
    .waitFor({ timeout: 4000 });
  assert(await second.isDisabled());
  await page
    .locator(".toast,.foundNotice")
    .first()
    .waitFor({ state: "hidden", timeout: 6000 });
  await page.setViewportSize({ width: 1440, height: 920 });
  await capture("Hybrid");
  await check("Hybrid");
  await go("Hardware");
  assert.equal(await page.getByText("GPU monitor", { exact: true }).count(), 2);
  await check("Hybrid hardware");
  await capture("Hybrid-hardware");
  await page.setViewportSize({ width: 800, height: 580 });
  for (const p of [
    "Dashboard",
    "Hardware",
    "Mining setup",
    "Node",
    "Settings",
  ]) {
    await go(p);
    await check("multi " + p);
  }
  await page.evaluate(() => (window.phase = "Idle"));
  await go("Mining setup");
  await page.waitForFunction(
    () => document.querySelector(".phase")?.textContent === "Idle",
  );
  await page.getByLabel("Mining device").selectOption("gpu");
  await page.waitForFunction(() => !window.saved.devices.hybrid);
  assert(await second.isChecked());
  await second.uncheck();
  await page.waitForFunction(() => window.saved.devices.extra.length === 0);
  assert.equal(
    await page.evaluate(() =>
      window.calls.some((c) => ["start", "stop"].includes(c)),
    ),
    false,
  );
  await page.goto(server.resolvedUrls.local[0] + "?linux");
  await page.getByText("No wallets yet").waitFor({ timeout: 5000 });
  await page
    .getByRole("button", { name: "Mining setup", exact: true })
    .waitFor();
  await page.getByRole("button", { name: "Watch address" }).click();
  await page
    .getByLabel("Public wallet address")
    .fill("mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed");
  await page.getByRole("button", { name: "Add address" }).click();
  await page.getByText("Selected wallet").waitFor();
  await go("My wallet");
  await page.getByRole("button", { name: "Receive", exact: true }).click();
  await page.getByRole("img", { name: "Mainnet receive QR" }).waitFor();
  await check("Linux QR");
  await page.getByTitle("Privacy mode").click();
  assert.equal(await page.locator(".receiveQR").count(), 0);
  await page.getByTitle("Privacy mode").click();
  await go("Mining setup");
  const selector = page.getByLabel("Mining device").first();
  for (const mode of ["cpu", "hybrid", "gpu"]) {
    await selector.selectOption(mode);
    await page.waitForFunction(
      (m) => document.querySelector("main select")?.value === m,
      mode,
      { timeout: 4000 },
    );
    assert.equal(
      await page.getByLabel("Adapt GPU workload").count(),
      mode === "cpu" ? 0 : 1,
    );
    await check("Linux " + mode);
  }
  await page.getByLabel("Adapt GPU workload").check();
  await page.getByText(/desktop idle time is unavailable/).waitFor();
  await page.getByRole("button", { name: "Silent", exact: true }).click();
  await page.getByText("Apply Smart Mining").click();
  await page.waitForFunction(
    () => window.saved?.smart?.enabled && window.saved.smart.active === 25,
  );
  await check("Linux Smart Mining");
  // Run this against both Unix fixtures. No native start/stop command is issued.
  const checkUnixUpdates = async (button) => {
    await page.getByText(`Installed · ${version}`).waitFor();
    assert.equal(await page.getByText("Install and restart").count(), 0);
    await page.getByLabel("Update channel").selectOption("Preview");
    await page.getByRole("button", { name: "Check now", exact: true }).click();
    await page.getByText("Available · v1.0.3-rc.1").waitFor();
    await page.getByText("Release notes · GitHub (unsigned)").click();
    await page.getByText("Candidate changes").waitFor();
    await page.evaluate(() => { window.badSignature = true; window.holdDownload = true; });
    await page.getByText("Download and verify").click();
    await page.getByText("2.5 MiB · 50%").waitFor({timeout:5000});
    await page.evaluate(() => {window.holdDownload = false; window.finishDownload();});
    await page.getByText(/signature verification failed/).waitFor();
    assert.equal(await page.getByText(button).count(), 0);
    await page.evaluate(() => (window.badSignature = false));
    await page.getByText("Download and verify").click();
    await page.getByText(button).click();
    await page.getByText("Installation cancelled.").waitFor();
    await page.getByLabel("Update channel").selectOption("Stable");
    assert.equal(await page.getByText(button).count(), 0);
    await page.getByRole("button", { name: "Check now", exact: true }).click();
    await page.getByText("No newer release on this channel.").waitFor();
    await page.getByLabel("Update channel").selectOption("Preview");
  };
  const checkBackground = async (option) => {
    await page.evaluate(() => {
      window.phase = "Mining";
    });
    await page
      .getByLabel("Mining device")
      .and(page.locator(":disabled"))
      .waitFor({ timeout: 5000 });
    assert(await page.getByLabel("Mining device").isDisabled());
    assert(await option.isEnabled());
    await option.uncheck();
    await page.waitForFunction(() => window.saved.tray === false);
    await option.check();
    await page.waitForFunction(() => window.saved.tray === true);
    assert.deepEqual(
      await page.evaluate(() =>
        window.calls
          .filter((cmd) => ["save_tray", "save", "start", "stop"].includes(cmd))
          .slice(-2),
      ),
      ["save_tray", "save_tray"],
    );
    await page.evaluate(() => {
      window.phase = "Idle";
      window.logsRequested = 1;
    });
    await page.locator("details[open] pre").waitFor({ timeout: 5000 });
    await go("Mining setup");
    assert(await option.isChecked());
  };
  const trayOption = page.getByLabel(/Keep running in the tray/);
  assert(await trayOption.isDisabled());
  await page.getByText(/System tray unavailable/).waitFor();
  await page.evaluate(() => {
    window.trayReady = true;
  });
  await trayOption.check({ timeout: 5000 });
  await page.waitForFunction(() => window.saved?.tray === true);
  await go("Settings");
  assert(await trayOption.isChecked());
  await page.getByText(/Choose Stop and quit/).waitFor();
  await go("Mining setup");
  await checkBackground(trayOption);
  await page.evaluate(() => {
    window.trayReady = false;
  });
  await page.getByText(/System tray unavailable/).waitFor({ timeout: 5000 });
  assert(await trayOption.isChecked());
  await trayOption.uncheck();
  await page.waitForFunction(() => !window.saved.tray);
  assert(await trayOption.isDisabled());
  for (const p of [
    "Hardware",
    "Node",
    "Logs",
    "Contacts",
    "Manage",
    "Overview",
    "Miners",
    "Blocks",
    "Settings",
  ]) {
    await go(p);
    await check("Linux " + p);
  }
  await page.getByText("Linux preview", { exact: true }).waitFor();
  await checkUnixUpdates("Install and restart");
  await toggles.last().waitFor();
  assert.equal(await toggles.count(), 8);
  assert.equal(await alerts.locator("input:checked").count(), 2);
  assert(await networkToggle.isChecked());
  assert(await toggles.last().isChecked());
  assert.equal(await alerts.getByText(/Windows/).count(), 0);
  await alerts.getByLabel("Block found").check();
  await page.waitForFunction(() => window.notificationPrefs?.block);
  await page.getByTitle("Privacy mode").click();
  await alerts.getByText(/New alerts always hide amounts/).waitFor();
  assert.equal(await page.evaluate(() => window.notificationPrivacy), true);
  await page.getByTitle("Privacy mode").click();
  await page.evaluate(() => {
    window.noAlerts = true;
  });
  await alerts.getByText("Send test").click();
  await alerts.getByText("Notification service unavailable.").waitFor();
  await page.evaluate(() => {
    window.noAlerts = false;
  });
  await alerts.getByText("Send test").click();
  await alerts.getByText(/Test accepted by the desktop/).waitFor();
  await go("Dashboard");
  await go("Settings");
  await alerts.getByLabel("Block found").waitFor();
  assert(await alerts.getByLabel("Block found").isChecked());
  const publicCommands = [
    "check_updates", "download_update", "install_update",
    "save_tray",
    "preferences",
    "save_notifications",
    "test_notification",
    "notification_privacy",
    "save",
    "integrity",
    "local_accounts",
    "configuration",
    "snapshot",
    "history",
    "public_data",
    "wallet_contacts",
    "watch_accounts",
    "wallet_activity",
    "receive_qr",
  ];
  assert.deepEqual(
    await page.evaluate(
      (allowed) => window.calls.filter((name) => !allowed.includes(name)),
      publicCommands,
    ),
    [],
  );
  await page.goto(server.resolvedUrls.local[0] + "?macos");
  await page.getByText("No wallets yet").waitFor({ timeout: 5000 });
  assert.equal(await page.getByText("Create wallet").count(), 1);
  assert.equal(await page.getByText("Mining controls →").count(), 1);
  await page.getByRole("button", { name: "Watch address" }).click();
  await page
    .getByLabel("Public wallet address")
    .fill("mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed");
  await page.getByRole("button", { name: "Add address" }).click();
  await page.getByText("Selected wallet").waitFor();
  await walletButton("Use for mining").click();
  await walletButton("Confirm payout").click();
  await page.waitForFunction(() => window.saved?.address);
  await go("Mining setup");
  const macDevice = page.getByLabel("Mining device");
  assert.deepEqual(
    await macDevice
      .locator("option")
      .evaluateAll((opts) => opts.map((o) => o.value).sort()),
    ["cpu", "gpu", "hybrid"],
  );
  assert.equal(await page.getByText("NVIDIA CUDA").count(), 0);
  await page.getByLabel("CPU threads").selectOption("2");
  await page.waitForFunction(
    // The mock records the request before React commits the updated settings.
    () => window.saved?.threads === 2 && window.saved?.cpu &&
      Array.from(document.querySelectorAll("label"))
        .find((label) => label.textContent.includes("CPU threads"))
        ?.querySelector("select")?.value === "2",
    null,
    { timeout: 5000 },
  );
  assert(await walletButton("Start mining").isEnabled());
  assert.equal(
    await page.evaluate(() => window.calls.includes("start")),
    false,
  );
  await check("Apple Silicon CPU");
  await macDevice.selectOption("gpu");
  await page.waitForFunction(
    () => window.saved?.gpu === "apple-metal" && !window.saved.cpu,
  );
  const ready = page
    .locator("button:enabled")
    .filter({ hasText: "Start mining" });
  await ready.waitFor({ timeout: 6000 });
  await walletButton("25%").first().click();
  await page.waitForFunction(() => window.saved.load === 25);
  await check("Apple Silicon Metal");
  await capture("macOS-Metal");
  await page.evaluate(() => {
    window.metalTemp = null;
  });
  await page
    .getByText("Sensor unavailable", { exact: true })
    .first()
    .waitFor({ timeout: 6000 });
  assert(await walletButton("Start mining").isDisabled());
  await page.evaluate(() => {
    window.metalTemp = 50;
  });
  await ready.waitFor({ timeout: 6000 });
  await go("Hardware");
  await page.getByText(/MFCMetalMiner/).waitFor({ timeout: 5000 });
  assert.equal(await page.getByText(/CUDA|NVIDIA/).count(), 0);
  await page.evaluate(() => {
    window.phase = "Mining";
  });
  await page.getByText("PID 33308", { exact: true }).waitFor({ timeout: 6000 });
  await page
    .getByText("25% load", { exact: true })
    .first()
    .waitFor({ timeout: 3000 });
  await page.getByText("1.50 GiB", { exact: true }).waitFor({ timeout: 3000 });
  assert.equal(
    await page
      .getByRole("meter", { name: "GPU utilization" })
      .getAttribute("aria-valuenow"),
    "37",
  );
  assert.equal(await page.getByText("VRAM", { exact: true }).count(), 0);
  await check("Apple Silicon Metal hardware");
  await capture("macOS-Metal-hardware");
  await go("Mining setup");
  assert(await macDevice.isDisabled());
  await page.evaluate(() => {
    window.phase = "Idle";
  });
  await ready.waitFor({ timeout: 6000 });
  await macDevice.selectOption("hybrid");
  await page.waitForFunction(
    () =>
      window.saved.devices.hybrid &&
      window.saved.gpu === "apple-metal" &&
      !window.saved.cpu,
  );
  assert.equal(await page.getByLabel("CPU threads").inputValue(), "2");
  await walletButton("75%").first().click();
  await page.waitForFunction(() => window.saved.load === 75);
  await page.getByLabel("Adapt GPU workload").check();
  await walletButton("Silent").click();
  await walletButton("Apply Smart Mining").click();
  await page.waitForFunction(
    () => window.saved.smart.enabled && window.saved.smart.active === 25,
  );
  await page.getByLabel("While using this Mac").waitFor();
  await check("Mac Hybrid Smart Mining");
  await page.evaluate(() => {
    window.phase = "Mining";
  });
  await go("Hardware");
  await page.getByText("PID 33308", { exact: true }).waitFor({ timeout: 6000 });
  await page
    .locator(".pair")
    .filter({ hasText: "CPU hashrate" })
    .getByText("12.00 MH/s", { exact: true })
    .first()
    .waitFor({ timeout: 3000 });
  await page
    .getByText(/25% load/)
    .first()
    .waitFor({ timeout: 3000 });
  await check("Mac Hybrid hardware");
  await capture("macOS-Hybrid-hardware");
  await page.evaluate(() => {
    window.phase = "Idle";
  });
  await go("Mining setup");
  await ready.waitFor({ timeout: 6000 });
  await macDevice.selectOption("cpu");
  await page.waitForFunction(() => window.saved.cpu && !window.saved.gpu);
  assert.equal(
    await page.evaluate(() => window.calls.includes("start")),
    false,
  );
  await go("My wallet");
  await page.getByRole("button", { name: "Receive", exact: true }).click();
  await page.getByRole("img", { name: "Mainnet receive QR" }).waitFor();
  await page.getByTitle("Privacy mode").click();
  assert.equal(await page.locator(".receiveQR").count(), 0);
  await page.getByTitle("Privacy mode").click();
  for (const p of [
    "Dashboard",
    "Hardware",
    "Node",
    "Logs",
    "History",
    "Contacts",
    "Manage",
    "Overview",
    "Miners",
    "Blocks",
    "Settings",
  ]) {
    await go(p);
    await check("macOS " + p);
  }
  await page.getByText("macOS preview", { exact: true }).waitFor();
  await checkUnixUpdates("Install and restart");
  const menuBar = page.getByLabel(/Keep running in the menu bar/);
  await menuBar.check();
  await page.waitForFunction(() => window.menuBar);
  await page.getByText(/Choose Stop and quit/).waitFor();
  await go("Mining setup");
  assert(await menuBar.isChecked());
  await page.getByText(/Minimizing or closing hides/).waitFor();
  await checkBackground(menuBar);
  await go("Settings");
  await toggles.last().waitFor();
  assert.equal(await toggles.count(), 8);
  assert(await toggles.last().isChecked());
  assert(await networkToggle.isChecked());
  assert.equal(await alerts.getByText(/Windows|CUDA/).count(), 0);
  await alerts.getByLabel("MFC received").check();
  await page.waitForFunction(() => window.notificationPrefs?.incoming);
  await page.getByTitle("Privacy mode").click();
  await alerts.getByText(/New alerts always hide amounts/).waitFor();
  assert.equal(await page.evaluate(() => window.notificationPrivacy), true);
  await page.getByTitle("Privacy mode").click();
  await page.evaluate(() => {
    window.noAlerts = true;
  });
  await alerts.getByText("Send test").click();
  await alerts.getByText("Notification service unavailable.").waitFor();
  await page.evaluate(() => {
    window.noAlerts = false;
  });
  await alerts.getByText("Send test").click();
  await alerts.getByText(/Test accepted by macOS/).waitFor();
  await page.evaluate(() => { window.testBanners = false; });
  await alerts.getByText("Send test").click();
  await alerts.getByText(/Banners are off/).waitFor();
  await go("My wallet");
  await go("Settings");
  await alerts.getByLabel("MFC received").waitFor();
  assert(await alerts.getByLabel("MFC received").isChecked());
  assert(await menuBar.isChecked());
  await menuBar.uncheck();
  await page.evaluate(() => {
    window.trayMissing = true;
  });
  await page.getByText(/Menu bar unavailable/).waitFor({ timeout: 6000 });
  assert(await menuBar.isDisabled());
  assert.deepEqual(
    await page.evaluate(() =>
      window.calls.filter(
        (cmd) =>
          ![
            "check_updates", "download_update", "install_update",
            "save_tray",
            "save",
            "history",
            "integrity",
            "local_analytics",
            "preferences",
            "save_notifications",
            "test_notification",
            "notification_privacy",
            "local_accounts",
            "configuration",
            "snapshot",
            "watch_accounts",
            "wallet_activity",
            "wallet_contacts",
            "public_data",
            "receive_qr",
          ].includes(cmd),
      ),
    ),
    [],
  );
  await page.goto(server.resolvedUrls.local[0] + "?macos");
  await walletButton("Import from phrase").click();
  await page.getByLabel("English recovery phrase").fill(recovery);
  await walletButton("Preview address").click();
  await page.getByLabel("New local password").fill("fixture password");
  await page.getByLabel("Repeat password").fill("fixture password");
  await walletButton("Encrypt and save").click();
  await walletButton("Send").click();
  await page.getByLabel("Recipient address").fill(other);
  await page.getByLabel("Amount in MFC").fill("1.2");
  await walletButton("Review transfer").click();
  await page.getByText("1.2015 MFC", { exact: true }).waitFor();
  await walletButton("Cancel").click();
  await page.waitForFunction(() => window.cancelledToken === "fixture");
  assert.equal(
    await page.evaluate(() => window.calls.includes("confirm_transfer")),
    false,
  );
  await go("Manage");
  await walletButton("Back up wallet").click();
  await page
    .getByLabel("Local password", { exact: true })
    .fill("fixture password");
  await page
    .getByLabel("New backup password")
    .fill("portable fixture password");
  await page.getByLabel("Repeat password").fill("portable fixture password");
  await walletButton("Save backup").click();
  await page.getByText(/Backup saved and verified/).waitFor();
  await walletButton("Done").click();
  await page.evaluate((a) => {
    window.restoreAddress = a;
  }, other);
  await walletButton("Restore from backup").click();
  await walletButton("Choose file").click();
  await page.getByLabel("Backup password").fill("portable fixture password");
  await walletButton("Verify backup").click();
  await page.getByLabel("New local password").fill("restored fixture password");
  await page.getByLabel("Repeat password").fill("restored fixture password");
  await walletButton("Restore account").click();
  await walletButton("Send").waitFor();
  assert.equal(await page.getByLabel("Wallet address").inputValue(), other);
  await page.goto(server.resolvedUrls.local[0] + "?macos");
  await walletButton("Create wallet").click();
  await walletButton("Generate 12 words").click();
  await page.locator(".localAccount li").last().waitFor();
  assert.equal(await page.locator(".localAccount li").count(), 12);
  await walletButton("I wrote them down").click();
  await page.getByLabel("Re-enter all 12 words").fill(recovery);
  await page.getByLabel("New local password").fill("fixture password");
  await page.getByLabel("Repeat password").fill("fixture password");
  await walletButton("Encrypt and save").click();
  await walletButton("Send").waitFor();
  assert.equal(await walletButton("Use for mining").count(), 0);
  for (const target of ["linux", "macos"]) {
    await page.goto(server.resolvedUrls.local[0] + "?" + target);
    await walletButton("Import from phrase").click();
    await page.getByLabel("English recovery phrase").fill(recovery);
    await walletButton("Preview address").click();
    await page.getByLabel("New local password").fill("1234567");
    await page.getByLabel("Repeat password").fill("1234567");
    await walletButton("Encrypt and save").click();
    await page.getByText("Use 8 to 256 characters.", { exact: true }).waitFor({ timeout: 3000 });
    await page.getByLabel("New local password").fill("local-08");
    await page.getByLabel("Repeat password").fill("local-08");
    await walletButton("Encrypt and save").click();
    await walletButton("Send").click();
    await page.getByLabel("Recipient address").fill(other);
    await page.getByLabel("Amount in MFC").fill("1.2");
    await walletButton("Review transfer").click();
    await page.getByText("1.2015 MFC", { exact: true }).waitFor();
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await page.waitForFunction(() => window.cancelledToken === "fixture");
    assert(await page.locator("main .content").isHidden());
    assert(await page.locator(".walletAside").isHidden());
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await walletButton("Lock now").waitFor({ timeout: 3000 });
    await minimizeUnlocked();
    await go("Settings");
    const preference = page.getByLabel("Lock wallet on minimize");
    assert.equal(await preference.isChecked(), false);
    await preference.check();
    await go("My wallet");
    await unlockView();
    await page.evaluate(() => window.walletEpoch++);
    await unlockView();
    assert.equal(await page.evaluate(() => window.calls.includes("confirm_transfer")), false);
    await go("Manage");
    await walletButton("Restore from backup").click();
    await page.evaluate((a) => {
      window.simulatePicker = true;
      window.restoreAddress = a;
    }, other);
    await walletButton("Choose file").click();
    await page.waitForFunction(() => typeof window.closePicker === "function");
    assert(await page.locator("main .content").isHidden());
    await page.evaluate(() => window.closePicker());
    await page.getByLabel("Backup password").fill("portable fixture password");
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await page.waitForFunction(() => window.forgottenBackup === "fake-file");
    await page.evaluate(() => {
      window.simulatePicker = false;
      window.dispatchEvent(new Event("focus"));
    });
    await unlockView();
    assert.equal(await page.getByLabel("Backup password").count(), 0);
    await walletButton("Restore from backup").click();
    await walletButton("Choose file").click();
    assert.equal(await page.getByLabel("Backup password").inputValue(), "");
    await page.getByLabel("Backup password").fill("portable fixture password");
    await walletButton("Verify backup").click();
    await page.getByLabel("New local password").fill("restored fixture password");
    await page.getByLabel("Repeat password").fill("restored fixture password");
    await walletButton("Restore account").click();
    await walletButton("Send").waitFor();
    assert.equal(await page.getByLabel("Wallet address").inputValue(), other);
    await go("Manage");
    await walletButton("Create account").click();
    await walletButton("Generate 12 words").click();
    await page.locator(".localAccount li").last().waitFor();
    await page.evaluate(() => window.dispatchEvent(new Event("blur")));
    await page.locator(".localAccount li").first().waitFor({state:"detached"});
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await walletButton("Unlock view").waitFor({timeout:4000});
    await go("Settings");
    assert.equal(await page.evaluate(() => window.calls.includes("check_updates")), false);
    await page.getByLabel("Check GitHub at startup").check();
    await page.getByLabel("Automatically download updates").check();
    await page.getByLabel("Notify on startup when an update is available").check();
    await page.reload();
    await page.waitForFunction(() => window.calls.includes("download_update"), null, {timeout: 5000});
    assert.deepEqual(await page.evaluate(() => window.updateRequest), {preview: true, notify: true});
    await go("Settings");
    assert.equal(await preference.isChecked(), true);
    await preference.uncheck();
    await page.getByText(/Signature verified/).waitFor();
    assert.equal(await page.evaluate(() => window.calls.includes("install_update")), false);
    await page.getByLabel("Notify on startup when an update is available").uncheck();
    await page.getByLabel("Automatically download updates").uncheck();
    await page.getByLabel("Check GitHub at startup").uncheck();
  }
  // Keep a synthetic account across application restarts.
  await page.evaluate(() => sessionStorage.setItem("fixtureLocal", "1"));
  for (const target of ["windows", "linux", "macos"]) {
    const open = async () => {
      if (target === "windows") await go("My wallet");
      await walletButton("Lock now").waitFor({ timeout: 5000 });
    };
    await page.goto(server.resolvedUrls.local[0] + "?" + target);
    await open();
    await walletButton("Lock now").click();
    await unlockView();
    await go("Settings");
    await startup.check();
    await idle.check();
    await minutes.fill("17");
    await page.reload();
    if (target === "windows") await go("My wallet");
    await unlockView();
    await go("Settings");
    assert.equal(await startup.isChecked(), true);
    assert.equal(await minutes.inputValue(), "17");
    await startup.uncheck();
    await idle.uncheck();
    await page.reload();
    await open();
  }
  for (const target of ["linux", "macos"]) {
    await page.evaluate(() => sessionStorage.setItem("updateFixture", "checking"));
    await page.goto(server.resolvedUrls.local[0] + "?" + target);
    await page.waitForFunction(() => window.calls.includes("update_ready"), null, { timeout: 5000 });
    await page.evaluate(() => sessionStorage.setItem("updateFixture", "restored"));
    await page.reload();
    await page.getByText(/previous version was restored/).waitFor({ timeout: 5000 });
    assert.equal(await page.evaluate(() => window.calls.includes("update_ready")), false);
  }
  await page.evaluate(() => {
    localStorage.removeItem("mymfc-layout");
    sessionStorage.setItem("updateFixture", "checking");
  });
  await page.reload();
  await page.getByText("Welcome to MyMFC").waitFor({timeout: 5000});
  await page.waitForFunction(() => window.calls.includes("update_ready"), null, {timeout: 5000});
  assert.equal(await page.evaluate(() => window.calls.includes("check_updates")), false);
  await page.evaluate(() => sessionStorage.removeItem("updateFixture"));
  await selectWalletOnly();
  await page.getByRole("button",{name:"Continue"}).click();
  await page.evaluate(() => (window.phase = "Mining"));
  await page.getByRole("button",{name:"Emergency stop"}).waitFor({timeout:5000});
  assert.equal(await nav.getByRole("button",{name:"Mining setup"}).count(),0);
  assert.deepEqual(errors, []);
  console.log("All views, phases and scaled viewport checks passed.");
} finally {
  await browser?.close();
  await new Promise((resolve) => server.httpServer.close(resolve));
}
