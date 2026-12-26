import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import {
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

const Trend = lazy(() => import("./Trend"));
const pages = {
  Overview: LayoutDashboard,
  Mining: Pickaxe,
  Network,
  History: HistoryIcon,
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
function App() {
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
    page === "Network",
  );
  const supply = usePoll<Supply>(
    "public_data",
    refresh,
    "supply",
    "",
    page === "Network",
  );
  const latest = usePoll<Block[]>(
    "public_data",
    refresh,
    "blocks",
    "",
    page === "Network",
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
    page === "Network",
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
    if (page !== "Mining") {
      go("Mining");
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
      setDraft(config);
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
            <code title={c.address}>{short(c.address)}</code>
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
    <div className="shell">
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
              <button
                key={p}
                aria-label={p}
                title={p}
                aria-current={p === page ? "page" : undefined}
                onClick={() => go(p)}
              >
                <Icon size={18} />
                {p}
              </button>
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
      </aside>
      <main ref={top}>
        <div className={"content " + page.toLowerCase()}>
          <div className="heading">
            <h1>{page}</h1>
            <span className="phase">
              <i className={l.phase === "Error" ? "bad" : active ? "on" : ""} />
              {l.phase}
            </span>
            <div className="grow" />
            {page === "Network" ? (
              <button onClick={open}>
                Mainnet explorer <ExternalLink size={14} />
              </button>
            ) : (
              <>
                {active && page === "Mining" && (
                  <button
                    disabled={l.phase === "Stopping"}
                    onClick={() => stop(false, true)}
                  >
                    <RotateCw size={15} /> Restart
                  </button>
                )}
                {active ? (
                  <button
                    className="normal-stop"
                    disabled={l.phase === "Stopping"}
                    onClick={() => stop()}
                  >
                    <Square size={14} fill="currentColor" />
                    Stop mining
                  </button>
                ) : (
                  (page === "Overview" || page === "Mining") && (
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
                  )
                )}
              </>
            )}
          </div>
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
            (page === "Network" && unavailable) ||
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
              hardware={hardware}
              history={history}
              wallet={a}
              progress={progress}
              payout={payout}
              onHistory={() => go("History")}
              onMining={() => go("Mining")}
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
                {node}
                {!c.cpu && <Schedule config={c} save={save} />}
              </div>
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
                    {l.logs
                      .map(([at, line]) => clock(at) + "  " + line)
                      .join("\n") || "No output yet."}
                  </pre>
                </details>
              </section>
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
              <Leaderboard race={r} address={c.address} />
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
              <Latest blocks={latest?.value} open={open} />
            </>
          )}
          {page === "History" && (
            <>
              <Sessions history={history} />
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
                            <td>{coins(e.amount)}</td>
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
                {a && <>Observed total · {coins(a.rewards.total)} MFC. </>}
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
                    in Mining.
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
                    MyMFC for MFCoin 2.0 · 0.1.0{" "}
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
      <footer className="statusbar">
        <span>
          <i className={online ? "on" : ""} />
          Mainnet{" "}
          {online
            ? "#" + fmt(n.bestBlock)
            : net?.error
              ? "offline"
              : "connecting…"}
        </span>
        {l.node ? (
          <>
            <span>{fmt(l.peers)} peers</span>
            <span>
              {l.phase === "Mining" ? "Node synced" : "Node #" + fmt(l.height)}
            </span>
          </>
        ) : (
          <span>Node stopped</span>
        )}
        <div className="grow" />
        {c.cpu && active ? (
          <span>CPU · {c.threads} threads</span>
        ) : (
          !!l.cuda && (
            <span>
              {l.phase === "Mining"
                ? "CUDA · " + snap.workload + "% load"
                : "CUDA · " + l.phase}
            </span>
          )
        )}
        <span>v0.1.0</span>
      </footer>
    </div>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
