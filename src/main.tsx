import {
  GpuPicker,
  DeviceBreakdown,
  Engine,
  Monitors,
  mode,
  switchMode,
  ids,
  combined,
} from "./Devices";
import { Analytics } from "./Analytics";
import { version, betaVersion } from "../package.json";
import { Features, readLayout, automaticHome, fullLayout, type Layout, type Feature } from "./Features";
import { Updates, useUpdates } from "./Updates";
import { Notifications } from "./Notifications";
import { useWalletSecurity, WalletSecurity } from "./WalletSecurity";
import { Wallet } from "./Wallet";
import {
  ChartNoAxesColumn,
  WalletCards,
  ContactRound,
  SlidersHorizontal,
} from "lucide-react";
import { Fragment, lazy, Suspense, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
  Cpu,
  Users,
  Blocks,
  Server,
  Eye,
  EyeOff,
  PanelLeft,
  PanelRight,
  Box,
  CircleAlert,
  Copy,
  ExternalLink,
  History as HistoryIcon,
  Info,
  LayoutDashboard,
  MessageSquare,
  Network,
  Octagon,
  Pickaxe,
  Play,
  RefreshCw,
  RotateCw,
  Settings,
  Square,
  Terminal,
  WifiOff,
  X,
  ChevronRight,
} from "lucide-react";
import { Schedule } from "./Schedule";
import { SmartMining } from "./SmartMining";
import { Overview } from "./Overview";
import { eta, useSync } from "./sync";
import {
  METAL_ID,
  supportedGpu,
  duration,
  clock,
  coins,
  fmt,
  rate,
  short,
  usePoll,
  type Account,
  type Block,
  type Config,
  type History,
  type Point,
  type Race,
  type Snapshot,
  type Status,
  type Supply,
} from "./data";
import {
  Empty,
  Latest,
  Leaderboard,
  Metric,
  NodePanel,
  Panel,
  Segments,
  Sessions,
} from "./panels";
import mark from "./assets/mymfc.png";
import appLicense from "../LICENSE?raw";
import dependencyText from "../docs/licenses/dependencies.txt?url";
import notices from "../THIRD_PARTY_NOTICES.md?raw";
import minerLicense from "../docs/licenses/MFCMiner.txt?raw";
import coinLicense from "../docs/licenses/MFCoin.txt?raw";
import "./style.css";
import "./concept.css";

const Trend = lazy(() => import("./Trend"));
const pages = {
  Overview: LayoutDashboard,
  Mining: Pickaxe,
  Hardware: Cpu,
  Analytics: ChartNoAxesColumn,
  History: HistoryIcon,
  Wallet: WalletCards,
  Contacts: ContactRound,
  Manage: SlidersHorizontal,
  Network,
  Miners: Users,
  Blocks,
  Node: Server,
  Logs: Terminal,
  Settings,
};
type Page = keyof typeof pages;
type Setup = { updateStatus?: "checking" | "restored" | "failed"; settings: Config; root: string; linux?: boolean; macos?: boolean };

function DeviceMode({
  config,
  capacity,
  save,
  disabled,
  macos,
}: {
  config: Config;
  capacity: number;
  save: (config: Config) => void;
  disabled?: boolean;
  macos?: boolean;
}) {
  return (
    <>
      <label className="pair">
        Mining device
        <select
          disabled={disabled}
          value={mode(config).toLowerCase()}
          onChange={(e) =>
            save({
              ...config,
              cpu: e.target.value === "cpu",
              gpu: macos ? (e.target.value === "cpu" ? "" : METAL_ID) : config.gpu,
              devices: {
                ...config.devices,
                hybrid: e.target.value === "hybrid",
              },
              threads: Math.min(config.threads, capacity),
            })
          }
        >
          <option value="gpu">{macos ? "Apple GPU · Metal" : "NVIDIA CUDA"}</option>
          <option value="cpu">CPU</option>
          <option value="hybrid">{macos ? "Hybrid · CPU + Metal" : "Hybrid · CPU + GPU"}</option>
        </select>
      </label>
      {(config.cpu || config.devices.hybrid) && (
        <label className="pair">
          CPU threads
          <select
            disabled={disabled}
            value={config.threads}
            onChange={(e) =>
              save({ ...config, threads: Number(e.target.value) })
            }
          >
            {config.threads > capacity && (
              <option disabled value={config.threads}>
                Unavailable
              </option>
            )}
            {Array.from({ length: capacity }, (_, i) => (
              <option key={i}>{i + 1}</option>
            ))}
          </select>
        </label>
      )}
    </>
  );
}
const labels: Record<Page, string> = {
  Overview: "Dashboard",
  Mining: "Mining setup",
  Hardware: "Hardware",
  Analytics: "Analytics",
  History: "History",
  Wallet: "My wallet",
  Contacts: "Contacts",
  Manage: "Manage",
  Network: "Overview",
  Miners: "Miners",
  Blocks: "Blocks",
  Node: "Node",
  Logs: "Logs",
  Settings: "Settings",
};
const startPages: Record<Feature, Page> = {
  wallet: "Wallet", mining: "Overview", overview: "Network", miners: "Miners", blocks: "Blocks",
};
function startPage(layout: Layout | null, unix: boolean): Page {
  if (!layout) return unix ? "Wallet" : "Overview";
  if (layout.home !== "default") return startPages[layout.home];
  const first = automaticHome(layout.visible, unix);
  return first ? startPages[first] : "Settings";
}
function App() {
  const [initialLayout] = useState(readLayout);
  const [layout, setLayout] = useState(initialLayout);
  const visible = (id: Feature) => !layout || layout.visible.includes(id);
  const mining = visible("mining");
  const [setup, setSetup] = useState<Setup>();
  const linux = setup?.linux === true;
  const macos = setup?.macos === true;
  const updates = useUpdates(!!setup, linux || macos);
  const [rail, setRail] = useState(false),
    [slim, setSlim] = useState(false),
    [privacy, setPrivacy] = useState(false);
  const changes = useRef<HTMLDialogElement>(null);
  const previous = useRef<{ start: number; blocks: number }>({
    start: 0,
    blocks: 0,
  });
  const [found, setFound] = useState(false);
  const [firstWallet, setFirstWallet] = useState(true);
  const [page, setPage] = useState<Page>("Overview");
  const walletPage =
    page === "Wallet" || page === "Manage" || page === "Contacts";
  const [walletPanel, setWalletPanel] = useState<HTMLDivElement | null>(null);
  const [miningPanel, setMiningPanel] = useState(false);
  const details = walletPage && !miningPanel;
  const [draft, setDraft] = useState<Config>();
  const [verification, setVerification] = useState("Checking…");
  const [licenses, setLicenses] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const security = useWalletSecurity(setError);
  const { minimize: lockOnMinimize, idle, minutes, startup } = security.prefs;
  const [days, setDays] = useState("7");
  const [series, setSeries] = useState("Hashrate");

  const followLog = useRef(true);
  const top = useRef<HTMLElement>(null);
  const log = useRef<HTMLPreElement>(null);
  const c = setup?.settings;
  const data = usePoll<Snapshot>("snapshot", 1);
  const snap = data?.value,
    l = snap?.live;
  const rendered = !!snap && !!setup;
  useEffect(() => {
    if (!rendered || setup?.updateStatus !== "checking") return;
    void invoke("update_ready").catch(() => setError("Update startup check failed."));
  }, [rendered, setup?.updateStatus]);
  useEffect(() => {
    if (!l) return;
    const old = previous.current;
    previous.current = { start: l.started, blocks: l.blocks };
    if (old.start === l.started && old.blocks < l.blocks) setFound(true);
  }, [l]);
  useEffect(() => {
    if (!found) return;
    const t = setTimeout(() => setFound(false), 3000);
    return () => clearTimeout(t);
  }, [found]);
  const [savingTray, setSavingTray] = useState(false);
  const trayAvailable = (!linux && !macos) || (!!snap?.trayAvailable && !data?.error);
  const progress = useSync(l, data?.time, data?.error);
  const active = l && l.phase !== "Idle" && l.phase !== "Error";
  const stats = usePoll<History>(
    "history",
    active ? 6 : 60,
    "",
    String(active),
    !!setup && (mining || !!active),
  );
  const refresh = c?.refresh ?? 30;
  const net = usePoll<Status>("public_data", refresh, "status");
  const race = usePoll<Race>(
    "public_data",
    refresh,
    "race",
    "",
    ["Network", "Miners", "Blocks", "Analytics"].includes(page),
  );
  const supply = usePoll<Supply>(
    "public_data",
    refresh,
    "supply",
    "",
    ["Network", "Miners", "Blocks"].includes(page),
  );
  const latest = usePoll<Block[]>(
    "public_data",
    refresh,
    "blocks",
    "",
    ["Network", "Miners", "Blocks"].includes(page),
  );
  const wallet = usePoll<Account>(
    "public_data",
    60,
    "account",
    c?.address,
    !!c?.address && mining && !!layout,
  );
  const analytics = usePoll<Point[]>(
    "public_data",
    300,
    days,
    "",
    ["Network", "Miners", "Blocks"].includes(page),
  );
  const history = stats?.value,
    n = net?.value,
    r = race?.value,
    a = wallet?.value;
  const selected =
    snap?.devices.find((g) => g.uuid === c?.gpu) ||
    (!c?.gpu ? snap?.devices[0] : undefined);
  const ok = verification === "Verified";
  const online = n && !net?.error;
  function verify() {
    setVerification("Checking…");
    invoke("integrity")
      .then(() => setVerification("Verified"))
      .catch((e) => setVerification(String(e)));
  }
  useEffect(() => {
    invoke<Setup>("configuration")
      .then((x) => {
        setPage(startPage(initialLayout, !!(x.linux || x.macos)));
        if (x.updateStatus === "restored")
          setError("Update failed. The previous version was restored.");
        if (x.updateStatus === "failed")
          setError("Update incomplete. Check the installed version and reinstall manually if needed.");
        verify();
        setSetup(x);
        setDraft(x.settings);
      })
      .catch((e) => setError(String(e)));
  }, [initialLayout]);
  useEffect(() => {
    if (!message) return;
    const t = setTimeout(() => setMessage(""), 3500);
    return () => clearTimeout(t);
  }, [message]);
  useEffect(() => {
    if (log.current && followLog.current)
      log.current.scrollTop = log.current.scrollHeight;
  }, [l?.logs, page]);

  const handled = useRef(0);
  useEffect(() => {
    if (
      !snap?.consoleRequest ||
      !setup ||
      !l ||
      handled.current === snap.consoleRequest
    )
      return;
    if (page !== "Logs") {
      go("Logs");
      return;
    }
    if (!log.current) return;
    handled.current = snap.consoleRequest;
    followLog.current = true;
    const details = log.current.closest("details");
    if (details) {
      details.open = true;
      details.scrollIntoView({ block: "end" });
    }
    log.current.scrollTop = log.current.scrollHeight;
  }, [snap?.consoleRequest, setup, l, page]);
  function go(p: Page) {
    followLog.current = true;
    setPage(p);
    setMiningPanel(false);
    top.current?.scrollTo(0, 0);
    setError("");
  }
  function external(site: string) {
    invoke("external", { site }).catch((e) => setError(String(e)));
  }
  function open() {
    external("explorer");
  }
  function copy() {
    if (c?.address)
      navigator.clipboard
        .writeText(c.address)
        .then(() => setMessage("Public address copied"))
        .catch(() => setError("Clipboard unavailable."));
  }
  async function save(config: Config) {
    try {
      if ((linux || macos) && config.tray !== c?.tray) {
        setSavingTray(true);
        await invoke("save_tray", { enabled: config.tray });
      } else await invoke("save", { config });
      setSetup({ ...setup!, settings: config });
      setDraft((previous) =>
        previous && walletPage && c?.address !== config.address
          ? { ...previous, address: config.address }
          : previous && page === "Settings" && config !== draft
            ? {
                ...previous,
                load: config.load,
                tray: config.tray,
                ...(config.cpu !== c?.cpu ||
                config.devices.hybrid !== c?.devices.hybrid
                  ? {
                      cpu: config.cpu,
                      threads: config.threads,
                      devices: {
                        ...previous.devices,
                        hybrid: config.devices.hybrid,
                      },
                    }
                  : {}),
              }
            : config,
      );
      setError("");
      setMessage("Settings saved");
    } catch (e) {
      setError(String(e));
    } finally {
      if (linux || macos) setSavingTray(false);
    }
  }
  async function stop(urgent = false, again = false) {
    try {
      await invoke("stop", { urgent, again });
    } catch (e) {
      setError(String(e));
    }
  }
  if (!c || !draft || !l || !snap)
    return (
      <div className="p-8">{error || data?.error || "Opening MyMFC…"}</div>
    );
  if (!layout && !active)
    return <Features initial={null} unix={linux || macos} warning={error} apply={(next) => {
      setLayout(next);
      setPage(startPage(next, linux || macos));
    }} />;
  const showControl = mining || details || !!active;
  const navPages = (Object.keys(pages) as Page[]).filter((p) => {
    if (p === "Settings") return true;
    if (p === "Wallet" || p === "Manage" || p === "Contacts") return visible("wallet");
    if (p === "Network") return visible("overview");
    if (p === "Miners") return visible("miners");
    if (p === "Blocks") return visible("blocks");
    return mining;
  });
  const networkStart = navPages.find(p => ["Network", "Miners", "Blocks"].includes(p));
  const cards = ids(c).map((id) => snap.devices.find((g) => g.uuid === id));
  const invalidCard = cards.some((g) => !g || !supportedGpu(g));
  const badThreads = (c.cpu || c.devices.hybrid) && c.threads > snap.capacity;
  const primary = l.workers.find((w) => w.id === c.gpu);
  const missing = badThreads
    ? "Set CPU threads"
    : !c.address
      ? "Set payout address"
      : !c.cpu && !c.gpu
        ? "Select GPU"
        : !ok
          ? "Check components"
          : invalidCard && !macos
            ? "Select GPU"
            : "";
  const unsafeTemperature = (macos && invalidCard) || cards.some(
    (g) => g?.temp == null || g.temp >= c.limit,
  );
  const background = (
    <>
      <label className="pair">
        Keep running in the {macos ? "menu bar" : "tray"} on minimize or close
        <input
          type="checkbox"
          checked={c.tray}
          disabled={savingTray || (!trayAvailable && !c.tray) || (active && !linux && !macos)}
          onChange={(e) => save({ ...c, tray: e.target.checked })}
        />
      </label>
      {(linux || macos) && (
        <small>
          {!trayAvailable
            ? macos
              ? "Menu bar unavailable. Closing MyMFC stops mining and exits."
              : "System tray unavailable. Closing MyMFC stops mining and exits. Enable AppIndicator support on your desktop to use the tray."
            : c.tray
              ? "Minimizing or closing hides MyMFC. Active sessions continue. Choose Stop and quit to exit."
              : "Closing stops mining and exits. Hide MyMFC keeps active sessions running."}
        </small>
      )}
    </>
  );
  const payout = (
    <>
      <div className="payout">
        {c.address ? (
          <>
            <code title={privacy ? undefined : c.address}>
              {privacy ? "••••••" : short(c.address)}
            </code>
            <button className="icon" title="Copy address" onClick={copy}>
              <Copy size={15} />
            </button>
            <button className="icon" title="Open account" onClick={open}>
              <ExternalLink size={15} />
            </button>
          </>
        ) : (
          <button className="link" onClick={() => go("Settings")}>
            Set payout address <ChevronRight size={14} />
          </button>
        )}
      </div>
    </>
  );
  const node = <NodePanel live={l} ok={ok} />;
  const hardware = <Monitors c={c} snap={snap} />;
  const unavailable = [race, supply, latest, analytics].some((x) => x?.error);

  return (
    <div
      className={
        "shell concept" +
        (showControl ? "" : " publicWide") +
        (rail ? " rail" : "") +
        (slim ? " slim" : "") +
        (found ? " found" : "")
      }
    >
      <aside>
        <div className="brand">
          <div className="logo">
            <img src={mark} alt="MyMFC" />
          </div>
          <button title="fraille.com" onClick={() => external("fraille")}>
            By <span>Fraille</span>
          </button>
        </div>
        <nav aria-label="Main navigation">
          {navPages.map((p) => {
            const Icon = pages[p];
            return (
              <Fragment key={p}>
                {p === "Overview" && <small>Mining</small>}
                {p === "Wallet" && <small>Wallet</small>}
                {p === networkStart && <small>Network</small>}
                {(p === "Node" || (!mining && p === "Settings")) && <small>System</small>}
                <button
                  aria-label={labels[p]}
                  title={labels[p]}
                  aria-current={p === page ? "page" : undefined}
                  onClick={() => go(p)}
                >
                  <Icon size={18} />
                  <span>{labels[p]}</span>
                </button>
              </Fragment>
            );
          })}
        </nav>
        <div className="grow" />
        {active && (
          <button
            aria-label="Emergency stop"
            title="Emergency stop"
            className="danger emergency"
            onClick={() => stop(true)}
          >
            <Octagon size={16} />
            Emergency stop
          </button>
        )}
        <button
          className="feedback"
          title="Feedback · fraille.com"
          aria-label="Feedback"
          onClick={() => external("feedback")}
        >
          <MessageSquare size={15} />
          <span>Feedback</span>
        </button>
        <button
          className="version"
          title={
            updates.result
              ? "Update available · " + updates.result
              : "View changes"
          }
          onClick={() => changes.current?.showModal()}
        >
          <span>v{version.split("-")[0]}</span> {updates.result ? "NEW" : version === betaVersion ? "BETA" : version.includes("-rc.") ? "RC" : version.includes("-dev.") ? "DEV" : ""}
        </button>
        <dialog ref={changes}>
          <header>
            <h2>MyMFC · {version === betaVersion ? version.split("-")[0] + " Beta" : version}</h2>
            <button onClick={() => changes.current?.close()}>Close</button>
          </header>
          {updates.result && (
            <button className="link" onClick={() => external("releases")}>
              View {updates.result} on GitHub
            </button>
          )}
          <p>1.0.2 Beta · Important MFCoin Mainnet alerts are on by default. Manage them in Settings → Notifications. MyMFC is now licensed under MIT.</p>
          <p>1.0.1 Beta · Mainnet ASERT support. Verify node 0.2.2 in Settings → Mining components before mining.</p>
          <p>1.0.0 Beta · Public testing build. Use disposable wallet accounts only.</p>
          <p>0.9.3 · Preview now includes release candidates. Review release notes and follow download progress in Settings → Updates.</p>
          <p>0.9.2 · Customize the sidebar and start page in Settings → Appearance. Update checks and notifications are on by default.</p>
          {linux && <p>0.9.1 · Signed updates, hardware monitoring and tray controls.</p>}
          {macos && <p>0.9.1 · Signed updates, Hybrid CPU + Metal, Smart Mining and menu bar controls.</p>}
          <p>
            0.8.0 · Linux preview with local mining, encrypted wallets and
            Mainnet data.
          </p>
          <p>0.7.0 · Windows setup and signed updates.</p>
          <p>
            0.6.0 · Contacts, MAX, activity filters and Windows notifications.
          </p>
          <p>
            0.5.1 · Wallet auto-lock, capture protection, encrypted backups, My
            wallet and Manage, wallet names, contextual controls and local
            password changes.
          </p>
          <p>
            0.5.0 · Local and watch-only wallets, transfers, receive QR codes
            and recent MFC activity.
          </p>
          <p>
            0.4.0 · Local analytics, CPU package energy and probability
            estimates.
          </p>
          <p>
            0.3.0 · Hybrid, multi-GPU, weekly scheduling and Smart Mining.
            Choose a GPU profile in Mining setup to adapt load to PC use and
            temperature.
          </p>
          <p>
            0.2.0 · Stability &amp; Recovery. Automatic retries apply only to a
            session you start. Stop mining cancels retries.
          </p>
          <p>
            Concept 07 · Unified dashboard, GPU telemetry history, local block
            observations and privacy mode.
          </p>
          <p>Previous preview · CPU mining, GPU schedules and tray controls.</p>
        </dialog>
      </aside>
      <main ref={top}>
        <div className={"content " + page.toLowerCase()}>
          <div className="heading">
            <button
              className="icon"
              title="Toggle navigation"
              onClick={() => setRail(!rail)}
            >
              <PanelLeft size={17} />
            </button>
            <h1>
              {page === "Network"
                ? "Network overview"
                : page === "Manage"
                  ? "Manage wallets"
                  : labels[page]}
            </h1>
            <div className="grow" />
            {page === "Network" && (
              <button className="link" onClick={open}>
                Explorer <ExternalLink size={14} />
              </button>
            )}
            <button
              className="icon"
              title="Privacy mode"
              aria-pressed={privacy}
              onClick={() => {
                setPrivacy(!privacy);
                void invoke("notification_privacy", {
                  enabled: !privacy,
                }).catch(() =>
                  setError("Could not change notification privacy."),
                );
              }}
            >
              {privacy ? <EyeOff size={18} /> : <Eye size={18} />}
            </button>
          </div>
          {l.phase === "Recovering" && page !== "Overview" && (
            <div className="recoveryLine" role="status">
              <span>{l.diagnosis}</span>
              <b>
                Retry {l.attempts}/3 · {l.retry_in}s
              </b>
            </div>
          )}
          {l.phase === "Synchronizing" &&
            l.diagnosis &&
            (page === "Overview" || page === "Node") && (
              <div className="recoveryLine" role="status">
                <span>{l.diagnosis}</span>
                <button className="link" onClick={() => go("Logs")}>
                  Open logs →
                </button>
              </div>
            )}
          {found && (
            <div className="foundNotice" role="status">
              <Box size={18} />
              Block found
            </div>
          )}
          {message && (
            <div className="toast" role="status">
              {message}
            </div>
          )}
          {(error || data.error || l.error || stats?.error) && (
            <div className="alert" role="alert">
              <CircleAlert size={16} />
              {error || data.error || l.error || stats?.error}
              {error && (
                <button className="icon ml-auto" onClick={() => setError("")}>
                  <X size={14} />
                </button>
              )}
            </div>
          )}
          {(net?.error ||
            (["Network", "Miners", "Blocks"].includes(page) && unavailable) ||
            wallet?.error) && (
            <div className="alert">
              <WifiOff size={16} />
              Some Mainnet data is unavailable. Previous readings may be stale.
              Retrying automatically.
            </div>
          )}
          {page === "Overview" && (
            <Overview
              live={l}
              config={c}
              gpu={selected}
              allReady={!missing && !unsafeTemperature}
              verification={verification}
              privacy={privacy}
              payout={payout}
              history={history}
              wallet={a}
              progress={progress}

              onHistory={() => go("History")}
              onMining={() => go("Logs")}
              onSettings={() => go("Settings")}
            />
          )}
          {page === "Mining" && (
            <>
              <div className="split">
                <Panel
                  title="Solo mining"
                  action={
                    <span className="muted">
                      {c.devices.hybrid
                        ? (macos ? "CPU + Metal" : "CPU + CUDA")
                        : c.cpu
                          ? "CPU"
                          : macos ? "Metal" : "NVIDIA CUDA"}
                    </span>
                  }
                >
                  <div className="rows">
                    <DeviceMode
                      macos={macos}
                      config={c}
                      capacity={snap.capacity}
                      save={save}
                      disabled={active}
                    />
                    {!c.cpu && (
                      <>
                        {!macos && <GpuPicker
                          c={c}
                          snap={snap}
                          active={active}
                          save={save}
                        />}
                        <div className="pair">
                          {c.smart.enabled ? "Base GPU load" : "GPU load"}
                          {snap.scheduled ? (
                            <b>{snap.workload}% · Scheduled</b>
                          ) : (
                            <Segments
                              current={c.load + "%"}
                              options={["25%", "50%", "75%", "100%"]}
                              onChange={(x) =>
                                save({ ...c, load: parseInt(x) })
                              }
                            />
                          )}
                        </div>
                        <label className="pair">
                          Stop at temperature
                          <select
                            disabled={active}
                            value={c.limit}
                            onChange={(e) =>
                              save({ ...c, limit: +e.target.value })
                            }
                          >
                            {[65, 70, 75, 80, 82, 85].map((t) => (
                              <option key={t} value={t}>
                                {t} °C
                              </option>
                            ))}
                          </select>
                        </label>
                      </>
                    )}
                    <label className="pair">
                      Network refresh
                      <select
                        disabled={active}
                        value={c.refresh}
                        onChange={(e) =>
                          save({ ...c, refresh: +e.target.value })
                        }
                      >
                        {[30, 60, 120].map((t) => (
                          <option key={t} value={t}>
                            {t} s
                          </option>
                        ))}
                      </select>
                    </label>
                    {background}
                    {active && (
                      <small>
                        Stop mining to change device, safety or refresh settings.
                        {!linux && !macos && " Tray settings are also locked."}
                      </small>
                    )}
                    <div className="pair">Public payout{payout}</div>
                    <div className="pair">
                      Current hashrate<b>{rate(l.rate)}</b>
                    </div>
                  </div>
                </Panel>
                {macos && <Panel title="Apple Silicon">
                  <div className="rows">
                    <div className="pair">Mainnet node<b>0.2.2 · ARM64</b></div>
                    <div className="pair">Components<b className={ok ? "" : "bad"}>{verification}</b></div>
                    <small>Start mining launches the local node. Mining waits for Mainnet sync. The first sync can use substantial disk space and network traffic.</small>
                    {c.cpu ? <small>Start with one thread. MyMFC cannot monitor CPU temperature. Stop mining before closing the lid.</small> : <>
                      {c.devices.hybrid && <small>CPU threads stay fixed. Only GPU temperature is monitored. A GPU safety stop ends both workers.</small>}
                      <div className="pair">Metal GPU<b className={unsafeTemperature ? "bad" : ""}>
                        {!selected ? "Checking…" : selected.temp == null ? "Sensor unavailable" : selected.temp + " °C"}
                      </b></div>
                      <small>{unsafeTemperature ? "Metal mining requires a current GPU temperature below the stop limit. Switch to CPU if your Mac has no supported sensor." : "GPU load controls the fraction of time spent mining. Missing readings or reaching the stop limit will stop the session."}</small>
                    </>}
                  </div>
                </Panel>}
                {!c.cpu && <Schedule config={c} save={save} />}
              </div>
              {!c.cpu && <SmartMining macos={macos} config={c} save={save} linux={linux} />}
              <div className="account-line">
                {active && page === "Mining" && (
                  <button
                    disabled={l.phase === "Stopping"}
                    onClick={() => stop(false, true)}
                  >
                    <RotateCw size={15} /> Restart
                  </button>
                )}
                <button className="link" onClick={() => go("Logs")}>
                  Open logs
                </button>
              </div>
            </>
          )}
          {page === "Hardware" && (
            <>
              {hardware}
              <Engine c={c} snap={snap} unix={linux || macos} />
            </>
          )}
          {page === "Node" && (
            <>
              {node}
              <Panel
                title="Session recovery"
                action={<small>{l.attempts ?? 0} / 3 retries used</small>}
              >
                <p className="note">
                  Worker failures trigger retries after 5, 15 and 45 seconds.
                  Stop mining cancels pending retries. Safety stops and closing
                  the application require a manual start.
                </p>
              </Panel>
              <Engine c={c} snap={snap} unix={linux || macos} />
              <button className="link" onClick={() => go("Logs")}>
                Open logs
              </button>
            </>
          )}
          {page === "Logs" && (
            <>
              <section>
                <details open>
                  <summary>
                    <Terminal size={16} />
                    Live console <small>{l.logs.length} lines</small>
                  </summary>
                  <pre
                    ref={log}
                    onScroll={(e) => {
                      const area = e.currentTarget;
                      followLog.current =
                        area.scrollHeight - area.scrollTop - area.clientHeight <
                        12;
                    }}
                  >
                    {privacy
                      ? "Logs hidden in privacy mode"
                      : l.logs
                          .map(([at, line]) => clock(at) + "  " + line)
                          .join("\n") || "No output yet."}
                  </pre>
                </details>
              </section>
              <button
                onClick={() =>
                  invoke("clear_logs").catch((e) => setError(String(e)))
                }
              >
                Clear console
              </button>
            </>
          )}
          {page === "Network" && (
            <>
              <section className="metrics">
                <Metric
                  label="Est. rate · 2,000 blocks"
                  value={rate(r?.networkHashrate)}
                />
                <Metric
                  label="Difficulty"
                  value={r ? BigInt(r.difficulty).toLocaleString("en-US") : "—"}
                />
                <Metric
                  label="Average block"
                  value={r?.averageBlockTime ?? "—"}
                  unit="s"
                />
                <Metric label="Best block" value={fmt(n?.bestBlock)} />
              </section>
              <div className="split">
                <Suspense
                  fallback={
                    <section>
                      <Empty>Loading chart…</Empty>
                    </section>
                  }
                >
                  <Trend
                    points={analytics?.value}
                    difficulty={series === "Difficulty"}
                    error={analytics?.error}
                    action={
                      <div className="flex gap-2">
                        <select
                          aria-label="Chart metric"
                          value={series}
                          onChange={(e) => setSeries(e.target.value)}
                        >
                          <option>Hashrate</option>
                          <option>Difficulty</option>
                        </select>
                        <select
                          aria-label="Days"
                          value={days}
                          onChange={(e) => setDays(e.target.value)}
                        >
                          {["7", "30", "90"].map((d) => (
                            <option value={d} key={d}>
                              {d}D
                            </option>
                          ))}
                        </select>
                      </div>
                    }
                  />
                </Suspense>
                <Panel title="Network health">
                  <div className="rows">
                    <div className="pair">
                      Public node<b>{online ? n.status : "—"}</b>
                    </div>
                    <div className="pair">
                      Finalized<b>{fmt(n?.finalizedBlock)}</b>
                    </div>
                    <div className="pair">
                      Finality lag<b>{fmt(n?.finalityLag)}</b>
                    </div>
                    <div className="pair">
                      Validators<b>{fmt(n?.validatorCount)}</b>
                    </div>
                    <div className="pair">
                      Peers per node
                      <b>{n?.publicNodePeers.join(" / ") || "—"}</b>
                    </div>
                  </div>
                </Panel>
              </div>

              <Panel title="Supply and rewards" action={<small>MFC</small>}>
                <div className="rows grid-cols-2">
                  <div className="pair">
                    Total<b>{coins(supply?.value?.totalSupply)}</b>
                  </div>
                  <div className="pair">
                    Circulating<b>{coins(supply?.value?.circulatingSupply)}</b>
                  </div>
                  <div className="pair">
                    PoW paid<b>{coins(n?.rewards.powPaid)}</b>
                  </div>
                  <div className="pair">
                    Treasury paid<b>{coins(n?.rewards.treasuryPaid)}</b>
                  </div>
                </div>
              </Panel>
            </>
          )}
          {page === "Miners" && (
            <Leaderboard
              race={
                privacy && r
                  ? {
                      ...r,
                      miners: r.miners.map((m, i) => ({
                        ...m,
                        address: "Hidden address " + i,
                        balance: "",
                      })),
                    }
                  : r
              }
              address={privacy ? "" : c.address}
            />
          )}
          {page === "Blocks" && <Latest blocks={latest?.value} open={open} />}
          {walletPage && (
            <Wallet
              key={privacy ? "private" : lockOnMinimize ? snap.walletEpoch : "visible"}
              showMining={mining}
              openOnStart={firstWallet && !startup && !privacy}
              setFirstWallet={setFirstWallet}
              idleMinutes={idle ? minutes : 0}
              epoch={snap.walletEpoch}
              lockOnMinimize={lockOnMinimize}
              linux={linux}
              macos={macos}
              contactsPage={page === "Contacts"}
              manage={page === "Manage"}
              navigate={(manage) => go(manage ? "Manage" : "Wallet")}
              side={walletPanel}
              privacy={privacy}
              payout={c.address}
              active={active ?? true}
              setPayout={(address) => save({ ...c, address })}
            />
          )}
          {page === "Analytics" && (
            <Analytics macos={macos} race={race?.error ? undefined : r} />
          )}
          {page === "History" && (
            <>
              <Sessions
                history={
                  privacy && history
                    ? {
                        ...history,
                        rows: history.rows.map((r) => ({
                          ...r,
                          address: "••••••",
                        })),
                      }
                    : history
                }
              />
              <small>
                Blocks are observed locally. Session averages use measured
                hashrate samples only.
              </small>
              {history?.points.length ? (
                <Suspense fallback={<Empty>Loading history…</Empty>}>
                  <Trend
                    local
                    points={history.points}
                    action={<small>Minute averages · 24h</small>}
                  />
                </Suspense>
              ) : null}
              <Panel title="Matched PoW payouts" action={payout}>
                {a?.rewards.recent.length ? (
                  <div className="scroll">
                    <table>
                      <thead>
                        <tr>
                          <th>Time</th>
                          <th>Source block</th>
                          <th>Paid at</th>
                          <th>Amount (MFC)</th>
                        </tr>
                      </thead>
                      <tbody>
                        {a.rewards.recent.map((e, i) => (
                          <tr key={i}>
                            <td>{new Date(e.time).toLocaleString()}</td>
                            <td>{fmt(e.block - 10)}</td>
                            <td>{fmt(e.block)}</td>
                            <td>{privacy ? "••••" : coins(e.amount)}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                ) : (
                  <Empty>
                    {c.address
                      ? "No matched payouts recorded."
                      : "Add a public address to view deposits."}
                  </Empty>
                )}
              </Panel>
              <small>
                {a && (
                  <>
                    Observed total · {privacy ? "••••" : coins(a.rewards.total)}{" "}
                    MFC.{" "}
                  </>
                )}
                Matched against finalized miner and treasury deposits, using the
                30 latest account events per refresh. History may be incomplete.{" "}
                {a?.pending ? "More deposits pending verification." : ""}
              </small>
            </>
          )}
          {page === "Settings" && (
            <>
              {macos ? (<>
                <Panel title="macOS preview">
                  <div className="rows">
                    <div className="pair">MyMFC<b>{version} · Apple Silicon</b></div>
                    {background}
                    <p>Experimental local wallets, encrypted backups and real Mainnet transfers. Use empty test accounts. CPU and Metal mining require the bundled ARM64 components.</p>
                    <small>Wallet details are hidden when you switch apps. Screen capture remains possible.</small>
                  </div>
                </Panel>
              </>) : null}
              {linux && (
                <Panel title="Linux preview">
                  <div className="rows">
                    <div className="pair">
                      MyMFC<b>{version} · x86_64</b>
                    </div>
                    {background}
                    <p>CPU, NVIDIA CUDA and Hybrid require the optional mining package.</p>
                    <small>Wallet details are hidden when you switch apps. Screen capture remains possible.</small>
                  </div>
                </Panel>
              )}
              <Panel title="Appearance">
                <Features initial={layout ?? fullLayout} unix={linux || macos} apply={(next) => {
                  setLayout(next);
                  setMessage("Layout saved");
                }} />
              </Panel>
              <WalletSecurity {...security} coversOnBlur={linux || macos} />
              {mining && <Panel
                title="Public payout address"
                action={
                  c.address && (
                    <button className="link" onClick={copy}>
                      Copy saved address <Copy size={14} />
                    </button>
                  )
                }
              >
                <div className="rows">
                  <input
                    disabled={active}
                    aria-label="Public Mainnet address"
                    spellCheck={false}
                    autoComplete="off"
                    placeholder="mfcx1…"
                    type={privacy ? "password" : "text"}
                    autoCapitalize="none"
                    value={draft.address}
                    maxLength={64}
                    onChange={(e) =>
                      setDraft({ ...draft, address: e.target.value.trim() })
                    }
                  />
                  <small>
                    Use only a public Mainnet address. Saving enables balance
                    lookups at mf.life. This does not add a wallet.
                  </small>
                  <div className="flex justify-end">
                    <button
                      className="primary"
                      disabled={active || draft.address === c.address}
                      onClick={() => save({ ...c, address: draft.address })}
                    >
                      Save address
                    </button>
                  </div>
                </div>
              </Panel>}
              <Notifications notices={snap.networkNotices} openAlerts={() => external("network-alerts")} privacy={privacy} linux={linux} macos={macos} />
              <Updates
                platform={macos ? "macOS" : linux ? "Linux" : "Windows"}
                active={!!active}
                state={updates}
                open={() => external("releases")}
              />
              {mining && <Panel
                title="Mining components"
                action={
                  <button onClick={verify}>
                    <RefreshCw size={14} />
                    Verify files
                  </button>
                }
              >
                <div className="rows">
                  <small>Mainnet ASERT requires node 0.2.2 from block #632,700. Older nodes are blocked.</small>
                  {macos ? <>
                    <div className="pair">Node 0.2.2 + Metal · ARM64<b className={ok ? "" : "bad"}>{verification}</b></div>
                    <code>{setup.root}/node-data</code>
                    {!ok && <small>Use a MyMFC.app build with the verified mining components.</small>}
                  </> : <>
                  <div className="pair">
                    {linux ? "Linux amd64" : "Windows x64"} · 1.10.4
                    <b className={ok ? "" : "bad"}>{verification}</b>
                  </div>
                  {linux ? (
                    <code>/usr/lib/mymfc/mining/1.10.4</code>
                  ) : (
                    <code>{setup.root}\components\1.10.4</code>
                  )}
                  {!ok && (
                    <small>
                      {linux
                        ? "Install mymfc-mining 1.10.4 and verify files."
                        : "Run MyMFC Setup and select Mining components to add the verified files."}{" "}
                      Wallet features work without them.
                    </small>
                  )}
                  </>}
                </div>
              </Panel>}
              <Panel title="Local storage">
                <div className="rows">
                  <code>
                    {setup.root}
                    {linux || macos ? "/" : "\\"}history.sqlite
                  </code>
                  {macos ? <small>Local keys are encrypted. Addresses and contacts are stored in plaintext. The selected address is queried at mf.life.</small> : linux ? (
                    <small>
                      Local keys and contacts are in wallet-v1.sqlite. Keep an
                      encrypted backup separately.
                    </small>
                  ) : (
                    <>
                      <small>
                        Session summaries · 365 days &nbsp; / &nbsp; Samples · 7
                        days &nbsp; / &nbsp; Console · 250 lines in memory
                      </small>
                      <div>
                        <button
                          disabled={!l.logs.length}
                          onClick={() =>
                            invoke("clear_logs").catch((e) =>
                              setError(String(e)),
                            )
                          }
                        >
                          Clear console
                        </button>
                      </div>
                    </>
                  )}
                </div>
              </Panel>
              <section>
                <details
                  onToggle={(e) => {
                    if (e.currentTarget.open && !licenses)
                      fetch(dependencyText)
                        .then((r) => r.text())
                        .then(setLicenses)
                        .catch(() =>
                          setError("Unable to read dependency licenses"),
                        );
                  }}
                >
                  <summary>
                    <Info size={16} />
                    MyMFC for MFCoin 2.0 · {version.split("-")[0]}{" "}
                    <small>About and licenses</small>
                  </summary>
                  <pre>
                    {["MyMFC · All-in-one desktop app for MFCoin 2.0", appLicense, notices, minerLicense, coinLicense, licenses].join("\n\n")}
                  </pre>
                </details>
              </section>
            </>
          )}
        </div>
      </main>

      {showControl && <aside className="control">
        <header>
          <h2>{details ? "Wallet details" : "Mining control"}</h2>
          <button
            className="icon"
            title={details ? "Toggle wallet details" : "Toggle mining controls"}
            onClick={() => setSlim(!slim)}
          >
            <PanelRight size={18} />
          </button>
        </header>
        {details && <div ref={setWalletPanel} className="walletAside" />}

        {walletPage && mining && (
          <button
            className="link walletToggle"
            onClick={() => setMiningPanel(!miningPanel)}
          >
            {details ? "Mining controls" : "Wallet details"} →
          </button>
        )}
        {(mining || active) && <span className="phase">
          <i className={l.phase === "Error" ? "bad" : active ? "on" : ""} />
          {l.phase}
        </span>}

        {(!details || active) && (
          <div className="primaryAction">
            {active ? (
              <button
                className="normal-stop"
                disabled={l.phase === "Stopping"}
                onClick={() => stop()}
              >
                <Square size={14} fill="currentColor" />
                {l.phase === "Recovering" ? "Cancel recovery" : "Stop mining"}
              </button>
            ) : (
              <button
                className="primary"
                disabled={!missing && (unsafeTemperature || !!data.error)}
                title={
                  !missing && unsafeTemperature
                    ? "Check the GPU temperature and sensor"
                    : undefined
                }
                onClick={() => {
                  if ((linux || macos) && (missing === "Select GPU" || badThreads))
                    go("Mining");
                  else if (missing) go("Settings");
                  else {
                    invoke("start").catch((e) => setError(String(e)));
                  }
                }}
              >
                {missing ? (
                  <Settings size={15} />
                ) : (
                  <Play size={15} fill="currentColor" />
                )}
                {missing || "Start mining"}
              </button>
            )}
          </div>
        )}
        {!details && mining && (
          <>
            <section>
              <h2>Device</h2>
              {!macos && <fieldset disabled={active}>
                <Segments
                  options={["GPU", "CPU", "Hybrid"]}
                  current={mode(c)}
                  onChange={(v) => save(switchMode(c, v, snap.capacity))}
                />
              </fieldset>}
              <button className="link model" onClick={() => go("Mining")}>
                <Cpu size={16} />
                {c.cpu
                  ? "CPU · " + c.threads + (c.threads === 1 ? " thread" : " threads")
                  : combined(c)
                    ? [
                        c.devices.hybrid ? "CPU" : null,
                        ids(c).length +
                          " GPU" +
                          (ids(c).length === 1 ? "" : "s"),
                      ]
                        .filter(Boolean)
                        .join(" + ")
                    : selected?.name.replace("NVIDIA GeForce ", "") ||
                      (macos ? "Apple GPU · Metal" : "Select GPU")}
              </button>
              {!c.cpu && (
                <>
                  <small>
                    {c.smart.enabled ? "Base GPU load" : "GPU workload"}
                  </small>
                  {snap.scheduled ? (
                    <div>{snap.workload}% · Schedule</div>
                  ) : (
                    <Segments
                      options={["25%", "50%", "75%", "100%"]}
                      current={c.load + "%"}
                      onChange={(v) => save({ ...c, load: parseInt(v) })}
                    />
                  )}
                  {!combined(c) && c.devices.caps[c.gpu] < 100 && (
                    <small>GPU limit · {c.devices.caps[c.gpu]}%</small>
                  )}
                  {c.smart.enabled && !combined(c) && (
                    <button
                      className="smartState link"
                      onClick={() => go("Mining")}
                      title="Smart Mining settings"
                    >
                      {primary?.reason && primary.load > 0 && !data.error ? (
                        <>
                          <span>{primary.reason}</span>
                          <b>{primary.load}% load</b>
                        </>
                      ) : (
                        "Smart Mining enabled"
                      )}
                    </button>
                  )}
                </>
              )}
            </section>
            <section>
              <h2>Device status</h2>
              {combined(c) ? (
                <DeviceBreakdown
                  c={c}
                  snap={snap}
                  open={() => go("Hardware")}
                />
              ) : c.cpu ? (
                <div className="pair">
                  Threads
                  <b>
                    {c.threads} / {snap.capacity}
                  </b>
                </div>
              ) : (
                <>
                  <div className="pair">
                    Temperature
                    <b className={unsafeTemperature ? "bad" : ""}>
                      {selected?.temp == null ? "—" : selected.temp + " °C"}
                    </b>
                  </div>
                  {!macos && <>
                  <div className="pair">
                    Power draw
                    <b>
                      {selected?.watts == null
                        ? "—"
                        : selected.watts.toFixed(1) + " W"}
                    </b>
                  </div>
                  <div className="pair" title="Megahashes per second per watt">
                    Efficiency
                    <b>
                      {l.rate && selected?.watts && !data.error
                        ? (l.rate / 1e6 / selected.watts).toFixed(2) + " MH/s/W"
                        : "—"}
                    </b>
                  </div>
                  <div className="pair">
                    VRAM
                    <b>
                      {selected?.used == null || !selected.total
                        ? "—"
                        : (selected.used / 1024).toFixed(1) +
                          " / " +
                          (selected.total / 1024).toFixed(1) +
                          " GiB"}
                    </b>
                  </div>
                  </>}
                  <div className="pair">
                    Schedule
                    <b>
                      {c.schedule.enabled
                        ? c.week.enabled
                          ? snap.scheduled
                            ? "Weekly"
                            : "Manual today"
                          : "Day / night"
                        : "Manual"}
                    </b>
                  </div>
                </>
              )}
              {combined(c) && (
                <div className="pair">
                  Schedule
                  <b>
                    {c.schedule.enabled
                      ? snap.scheduled
                        ? c.week.enabled
                          ? "Weekly"
                          : "Day / night"
                        : "Manual today"
                      : "Manual"}
                  </b>
                </div>
              )}
              {page !== "Overview" && (
                <div className="pair">
                  Hashrate<b>{rate(l.rate)}</b>
                </div>
              )}
            </section>
            <section className="bottomNode">
              <header>
                <h2>Local node</h2>
                <button className="link" onClick={() => go("Node")}>
                  {l.phase === "Mining"
                    ? "Synced"
                    : l.node || l.phase === "Recovering"
                      ? l.phase
                      : "Stopped"}
                </button>
              </header>
              {l.phase === "Synchronizing" && progress?.seconds && (
                <div
                  className="pair"
                  title="Based on recent sync speed. Mining starts after the node is ready."
                >
                  Est. time left<b>{eta(progress.seconds)}</b>
                </div>
              )}
              <div className="pair">
                Height<b>{fmt(l.height)}</b>
              </div>
              <div className="pair">
                Peers<b>{fmt(l.peers)}</b>
              </div>
              <div
                className="pair"
                title="Time since the last observed local height increase"
              >
                Last block
                <b>
                  {l.last_head_change
                    ? duration(
                        Math.floor(Date.now() / 1000) - l.last_head_change,
                      )
                    : "—"}
                </b>
              </div>
              <div className="pair">
                Mainnet
                <b>
                  {online
                    ? "#" + fmt(n.bestBlock)
                    : net?.error
                      ? "Offline"
                      : "…"}
                </b>
              </div>
            </section>
          </>
        )}
      </aside>}
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
