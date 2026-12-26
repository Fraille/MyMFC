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
import { Overview } from "./Overview";
import { useSync } from "./sync";
import {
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
  Hardware,
  Latest,
  Leaderboard,
  Metric,
  NodePanel,
  Panel,
  Segments,
  Sessions,
} from "./panels";
import mark from "./assets/mymfc.png";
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
  History: HistoryIcon,
  Network,
  Miners: Users,
  Blocks,
  Node: Server,
  Logs: Terminal,
  Settings,
};
type Page = keyof typeof pages;
type Setup = { settings: Config; root: string };
function DeviceMode({
  config,
  capacity,
  save,
  disabled,
}: {
  config: Config;
  capacity: number;
  save: (config: Config) => void;
  disabled?: boolean;
}) {
  return (
    <>
      <label className="pair">
        Mining device
        <select
          disabled={disabled}
          value={config.cpu ? "cpu" : "gpu"}
          onChange={(e) =>
            save({
              ...config,
              cpu: e.target.value === "cpu",
              threads: Math.min(config.threads, capacity),
            })
          }
        >
          <option value="gpu">NVIDIA CUDA</option>
          <option value="cpu">CPU</option>
        </select>
      </label>
      {config.cpu && (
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
function Schedule({
  config,
  save,
}: {
  config: Config;
  save: (config: Config) => void;
}) {
  const [draft, set] = useState(config.schedule);
  const invalid = draft.day === draft.night || draft.day < 0 || draft.night < 0;
  return (
    <Panel
      title="GPU schedule"
      action={<span className="muted">Local time</span>}
    >
      <div className="rows">
        <label className="pair">
          Use schedule
          <input
            type="checkbox"
            checked={draft.enabled}
            onChange={(e) => set({ ...draft, enabled: e.target.checked })}
          />
        </label>
        {(["day", "night"] as const).map((time) => {
          const level = time === "day" ? "daylight" : "overnight";
          const label = time === "day" ? "Day" : "Night";
          const t = draft[time];
          return (
            <div className="pair" key={time}>
              {label}
              <input
                aria-label={label + " start"}
                type="time"
                value={
                  t < 0
                    ? ""
                    : String(Math.floor(t / 60)).padStart(2, "0") +
                      ":" +
                      String(t % 60).padStart(2, "0")
                }
                style={{ width: "9em", padding: "5px" }}
                onChange={(e) =>
                  set({
                    ...draft,
                    [time]: e.target.value
                      ? e.target.valueAsNumber / 60000
                      : -1,
                  })
                }
              />
              <select
                aria-label={label + " load"}
                value={draft[level]}
                onChange={(e) =>
                  set({ ...draft, [level]: Number(e.target.value) })
                }
              >
                {[25, 50, 75, 100].map((v) => (
                  <option key={v} value={v}>
                    {v}%
                  </option>
                ))}
              </select>
            </div>
          );
        })}
        <small>
          {invalid
            ? "Choose two different start times."
            : "Only adjusts GPU workload during a session. Never starts mining."}
        </small>
        <button
          disabled={invalid}
          onClick={() => save({ ...config, schedule: draft })}
        >
          Apply schedule
        </button>
      </div>
    </Panel>
  );
}
const labels: Record<Page, string> = {
  Overview: "Dashboard",
  Mining: "Mining setup",
  Hardware: "Hardware",
  History: "History",
  Network: "Overview",
  Miners: "Miners",
  Blocks: "Blocks",
  Node: "Node",
  Logs: "Logs",
  Settings: "Settings",
};
function App() {
  const [rail, setRail] = useState(false),
    [slim, setSlim] = useState(false),
    [privacy, setPrivacy] = useState(false);
  const changes = useRef<HTMLDialogElement>(null);
  const previous = useRef<{ start: number; blocks: number }>({
    start: 0,
    blocks: 0,
  });
  const [found, setFound] = useState(false);
  const [page, setPage] = useState<Page>("Overview");
  const [setup, setSetup] = useState<Setup>();
  const [draft, setDraft] = useState<Config>();
  const [verification, setVerification] = useState("Checking…");
  const [licenses, setLicenses] = useState("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [days, setDays] = useState("7");
  const [series, setSeries] = useState("Hashrate");

  const followLog = useRef(true);
  const top = useRef<HTMLElement>(null);
  const log = useRef<HTMLPreElement>(null);
  const c = setup?.settings;
  const data = usePoll<Snapshot>("snapshot", 1);
  const snap = data?.value,
    l = snap?.live;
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
  const progress = useSync(l, data?.time, data?.error);
  const active = l && l.phase !== "Idle" && l.phase !== "Error";
  const stats = usePoll<History>(
    "history",
    active ? 6 : 60,
    "",
    String(active),
  );
  const refresh = c?.refresh ?? 30;
  const net = usePoll<Status>("public_data", refresh, "status");
  const race = usePoll<Race>(
    "public_data",
    refresh,
    "race",
    "",
    ["Network", "Miners", "Blocks"].includes(page),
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
    !!c?.address,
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
    verify();
    invoke<Setup>("configuration")
      .then((x) => {
        setSetup(x);
        setDraft(x.settings);
      })
      .catch((e) => setError(String(e)));
  }, []);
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
      await invoke("save", { config });
      setSetup({ settings: config, root: setup!.root });
      setDraft((previous) =>
        previous && page === "Settings" && config !== draft
          ? {
              ...previous,
              load: config.load,
              ...(config.cpu !== c?.cpu
                ? { cpu: config.cpu, threads: config.threads }
                : {}),
            }
          : config,
      );
      setError("");
      setMessage("Settings saved");
    } catch (e) {
      setError(String(e));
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
  const missing = !c.address
    ? "Set payout address"
    : !c.cpu && !c.gpu
      ? "Select GPU"
      : !ok
        ? "Check components"
        : !c.cpu && (!selected || Number(selected.compute) < 7.5)
          ? "Select GPU"
          : "";
  const unsafeTemperature =
    !c.cpu && (selected?.temp == null || selected.temp >= c.limit);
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
  const hardware = c.cpu ? (
    <Panel title="CPU mining">
      <div className="rows">
        <div className="pair">
          Worker threads
          <b>
            {c.threads} / {snap.capacity}
          </b>
        </div>
        <small>
          The node runs CPU workers after sync. GPU limits and temperature
          protection apply only to CUDA.
        </small>
      </div>
    </Panel>
  ) : (
    <Hardware
      limit={c.limit}
      gpu={selected}
      error={
        snap.sensorError ||
        (c.gpu && !selected ? "Selected GPU unavailable" : null)
      }
    />
  );
  const unavailable = [race, supply, latest, analytics].some((x) => x?.error);

  return (
    <div
      className={
        "shell concept" +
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
          {(Object.keys(pages) as Page[]).map((p) => {
            const Icon = pages[p];
            return (
              <Fragment key={p}>
                {p === "Overview" && <small>Mining</small>}
                {p === "Network" && <small>Network</small>}
                {p === "Node" && <small>System</small>}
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
          className="version"
          title="View changes"
          onClick={() => changes.current?.showModal()}
        >
          <span>v0.2.0</span> DEV
        </button>
        <dialog ref={changes}>
          <header>
            <h2>MyMFC · Development build</h2>
            <button onClick={() => changes.current?.close()}>Close</button>
          </header>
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
            <h1>{page === "Network" ? "Network overview" : labels[page]}</h1>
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
              onClick={() => setPrivacy(!privacy)}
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
                      {c.cpu ? "CPU" : "NVIDIA CUDA"}
                    </span>
                  }
                >
                  <div className="rows">
                    <DeviceMode
                      config={c}
                      capacity={snap.capacity}
                      save={save}
                      disabled={active}
                    />
                    {!c.cpu && (
                      <>
                        <div className="pair">
                          GPU
                          <select
                            aria-label="GPU"
                            disabled={active}
                            value={c.gpu}
                            onChange={(e) =>
                              save({ ...c, gpu: e.target.value })
                            }
                          >
                            <option value="">Select device</option>
                            {snap.devices.map((g) => (
                              <option key={g.uuid} value={g.uuid}>
                                {g.index} · {g.name}
                              </option>
                            ))}
                          </select>
                        </div>
                        <div className="pair">
                          GPU load
                          {c.schedule.enabled ? (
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
                        <div className="pair">
                          Safety stop<b>{c.limit} °C</b>
                        </div>
                      </>
                    )}
                    <div className="pair">Public payout{payout}</div>
                    <div className="pair">
                      Current hashrate<b>{rate(l.rate)}</b>
                    </div>
                  </div>
                </Panel>
                {!c.cpu && <Schedule config={c} save={save} />}
              </div>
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
              <Panel title="Mining engine">
                <div className="rows">
                  <div className="pair">
                    mfc-node.exe<b>{l.node ? "PID " + l.node : "Stopped"}</b>
                  </div>
                  {c.cpu ? (
                    <div className="pair">
                      CPU threads<b>{c.threads}</b>
                    </div>
                  ) : (
                    <>
                      <div className="pair">
                        MFCCudaMiner.exe
                        <b>{l.cuda ? "PID " + l.cuda : "Stopped"}</b>
                      </div>
                      <div className="pair">
                        Driver / Compute capability
                        <b>
                          {selected
                            ? selected.driver + " / " + selected.compute
                            : "—"}
                        </b>
                      </div>
                    </>
                  )}
                </div>
              </Panel>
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
              <Panel title="Mining engine">
                <div className="rows">
                  <div className="pair">
                    mfc-node.exe<b>{l.node ? "PID " + l.node : "Stopped"}</b>
                  </div>
                  {c.cpu ? (
                    <div className="pair">
                      CPU threads<b>{c.threads}</b>
                    </div>
                  ) : (
                    <>
                      <div className="pair">
                        MFCCudaMiner.exe
                        <b>{l.cuda ? "PID " + l.cuda : "Stopped"}</b>
                      </div>
                      <div className="pair">
                        Driver / Compute capability
                        <b>
                          {selected
                            ? selected.driver + " / " + selected.compute
                            : "—"}
                        </b>
                      </div>
                    </>
                  )}
                </div>
              </Panel>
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
              <Panel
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
                    lookups at mf.life.
                  </small>
                </div>
              </Panel>
              <Panel title="Mining preferences">
                {active && (
                  <p className="note">
                    Stop the session to edit preferences. GPU load is available
                    in Mining setup.
                  </p>
                )}
                <fieldset disabled={active} className="rows">
                  <DeviceMode
                    config={draft}
                    capacity={snap.capacity}
                    save={setDraft}
                  />
                  {!draft.cpu && (
                    <>
                      <label className="pair">
                        NVIDIA device
                        <select
                          value={draft.gpu}
                          onChange={(e) =>
                            setDraft({ ...draft, gpu: e.target.value })
                          }
                        >
                          <option value="">Select device</option>
                          {snap.devices.map((g) => (
                            <option key={g.uuid} value={g.uuid}>
                              {g.index} · {g.name}
                            </option>
                          ))}
                        </select>
                      </label>
                      <label className="pair">
                        Stop at temperature
                        <select
                          value={draft.limit}
                          onChange={(e) =>
                            setDraft({ ...draft, limit: +e.target.value })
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
                      value={draft.refresh}
                      onChange={(e) =>
                        setDraft({ ...draft, refresh: +e.target.value })
                      }
                    >
                      {[30, 60, 120].map((t) => (
                        <option key={t} value={t}>
                          {t} s
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="pair">
                    Keep running in the tray on minimize or close
                    <input
                      type="checkbox"
                      checked={draft.tray}
                      onChange={(e) =>
                        setDraft({ ...draft, tray: e.target.checked })
                      }
                    />
                  </label>
                  <div className="flex justify-end">
                    <button
                      className="primary"
                      disabled={active}
                      onClick={() => save(draft)}
                    >
                      Save settings
                    </button>
                  </div>
                </fieldset>
              </Panel>
              <Panel
                title="Mining components"
                action={
                  <button onClick={verify}>
                    <RefreshCw size={14} />
                    Verify files
                  </button>
                }
              >
                <div className="rows">
                  <div className="pair">
                    Windows x64 · 1.10.2
                    <b className={ok ? "" : "bad"}>{verification}</b>
                  </div>
                  <code>{setup.root}\components\1.10.2</code>
                </div>
              </Panel>
              <Panel title="Local storage">
                <div className="rows">
                  <code>{setup.root}\history.sqlite</code>
                  <small>
                    Session summaries · 365 days &nbsp; / &nbsp; Samples · 7
                    days &nbsp; / &nbsp; Console · 250 lines in memory
                  </small>
                  <div>
                    <button
                      disabled={!l.logs.length}
                      onClick={() =>
                        invoke("clear_logs").catch((e) => setError(String(e)))
                      }
                    >
                      Clear console
                    </button>
                  </div>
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
                    MyMFC for MFCoin 2.0 · 0.2.0{" "}
                    <small>About and licenses</small>
                  </summary>
                  <pre>
                    {[notices, minerLicense, coinLicense, licenses].join(
                      "\n\n",
                    )}
                  </pre>
                </details>
              </section>
            </>
          )}
        </div>
      </main>
      <aside className="control">
        <header>
          <h2>Mining control</h2>
          <button
            className="icon"
            title="Toggle mining controls"
            onClick={() => setSlim(!slim)}
          >
            <PanelRight size={18} />
          </button>
        </header>
        <span className="phase">
          <i className={l.phase === "Error" ? "bad" : active ? "on" : ""} />
          {l.phase}
        </span>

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
                if (missing) go("Settings");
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
        <section>
          <h2>Device</h2>
          <fieldset disabled={active}>
            <Segments
              options={["GPU", "CPU"]}
              current={c.cpu ? "CPU" : "GPU"}
              onChange={(v) =>
                save({
                  ...c,
                  cpu: v === "CPU",
                  threads: Math.min(c.threads, snap.capacity),
                })
              }
            />
          </fieldset>
          <button className="link model" onClick={() => go("Mining")}>
            <Cpu size={16} />
            {c.cpu
              ? "CPU · " + c.threads + " threads"
              : selected?.name.replace("NVIDIA GeForce ", "") || "Select GPU"}
          </button>
          {!c.cpu && (
            <>
              <small>GPU workload</small>
              {c.schedule.enabled ? (
                <div>{snap.workload}% · Schedule</div>
              ) : (
                <Segments
                  options={["25%", "50%", "75%", "100%"]}
                  current={c.load + "%"}
                  onChange={(v) => save({ ...c, load: parseInt(v) })}
                />
              )}
            </>
          )}
        </section>
        <section>
          <h2>Device status</h2>
          {c.cpu ? (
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
              <div className="pair">
                Schedule<b>{c.schedule.enabled ? "Day / night" : "Manual"}</b>
              </div>
            </>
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
                ? duration(Math.floor(Date.now() / 1000) - l.last_head_change)
                : "—"}
            </b>
          </div>
          <div className="pair">
            Mainnet
            <b>
              {online ? "#" + fmt(n.bestBlock) : net?.error ? "Offline" : "…"}
            </b>
          </div>
        </section>
      </aside>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
