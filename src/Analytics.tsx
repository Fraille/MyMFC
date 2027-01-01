import { invoke } from "@tauri-apps/api/core";
import { Download } from "lucide-react";
import { lazy, Suspense, useState } from "react";
import { usePoll, rate, fmt, duration, type Race } from "./data";
import { Panel, Segments, Empty } from "./panels";
import "./analytics.css";
import {
  series,
  difficultyHistory,
  type Metric,
  type Bin,
} from "./analyticsSeries";
import type { Point } from "./data";
const Trend = lazy(() => import("./Trend"));

type Row = {
  start: number;
  device: string;
  count: number;
  min: number;
  avg: number;
  max: number;
  peak: number | null;
  gpu: number | null;
  seconds: number | null;
  package: number | null;
  graphics: number | null;
  hashes: number | null;
  blocks: number;
  active: number;
  work: number;
  covered: number;
};
const devices = ["CPU", "GPU", "Hybrid"];
function mode(r: Row) {
  return r.device.startsWith("CPU")
    ? r.device.includes(" + ")
      ? "Hybrid"
      : "CPU"
    : "GPU";
}
const pretty = (n: number) => rate(Math.round(n));
const sum = (rows: Row[], f: (r: Row) => number) =>
  rows.reduce((s, r) => s + f(r), 0);
function summary(rows: Row[]) {
  const seconds = sum(rows, (r) => r.seconds ?? 0);
  const cpu = sum(rows, (r) => r.package ?? 0);
  const gpu = sum(rows, (r) => r.graphics ?? 0);
  const joules = cpu + gpu;
  return {
    avg: sum(rows, (r) => r.avg * r.count) / sum(rows, (r) => r.count),
    low: Math.min(...rows.map((r) => r.min)),
    high: Math.max(...rows.map((r) => r.max)),
    blocks: sum(rows, (r) => r.blocks),
    seconds,
    cpu,
    gpu,
    joules,
    eff: sum(rows, (r) => r.hashes ?? 0) / joules / 1e6,
  };
}
function Numbers({ values }: { values: [string, string][] }) {
  return (
    <section className="analyticNumbers">
      {values.map(([k, v]) => (
        <div key={k}>
          <small>{k}</small>
          <strong>{v}</strong>
        </div>
      ))}
    </section>
  );
}
function ExportCsv({ period, filter }: { period: string; filter: string }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  async function save() {
    setBusy(true);
    setMessage("");
    try {
      const name = await invoke<string>("export_analytics", { period, filter });
      setMessage("Saved to Downloads · " + name);
    } catch {
      setMessage("Export failed. Check Downloads permissions and try again.");
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="csvAction">
      <button className="link" disabled={busy} onClick={save}>
        <Download size={14} />
        {busy ? "Saving…" : "Export CSV"}
      </button>
      {message && <small role="status">{message}</small>}
    </div>
  );
}

function Luck({ rows, race }: { rows: Row[]; race: Race }) {
  const active = sum(rows, (r) => r.active);
  const work = sum(rows, (r) => r.work);
  const found = sum(rows, (r) => r.covered);
  const expected = work / race.networkHashrate / race.averageBlockTime;
  const excluded = sum(rows, (r) => r.blocks) - found;
  return (
    <Panel title="Mining luck" action={<small>Current network estimate</small>}>
      {expected > 0 ? (
        <div className="rows">
          <Numbers
            values={[
              ["Measured time", duration(active)],
              [
                "Expected blocks",
                expected < 0.001 ? "<0.001" : expected.toFixed(3),
              ],
              ["Local finds", fmt(found)],
              [
                "Actual / expected",
                fmt(Math.round((100 * found) / expected)) + "%",
              ],
            ]}
          />
          <small>
            100% means finds match the estimate. Short runs vary widely. Only
            continuous measured intervals count.{" "}
            {excluded > 0 &&
              fmt(excluded) + " finds outside those intervals excluded."}
          </small>
        </div>
      ) : (
        <Empty>Waiting for consecutive hashrate readings.</Empty>
      )}
    </Panel>
  );
}
type Dashboard = { sessions: Row[]; energy: Bin[]; step: number };
function EnergyTrend({
  snapshot,
  filter,
}: {
  snapshot: Dashboard;
  filter: string;
}) {
  const [metric, setMetric] = useState<Metric>("Power");
  const data = series(snapshot.energy, snapshot.step, filter, metric);
  const step = snapshot.step;
  const interval =
    step < 60
      ? step + " s"
      : step < 3600
        ? step / 60 + " min"
        : step / 3600 + " h";
  const settings = {
    Power: { title: "Average power", unit: "W", decimals: 1 },
    Energy: { title: "Energy per interval", unit: "Wh", decimals: 3 },
    Efficiency: { title: "Mining efficiency", unit: "MH/J", decimals: 2 },
  }[metric];
  return (
    <Suspense fallback={<Empty>Loading chart…</Empty>}>
      <Trend
        history={{
          ...settings,
          data,
          hint:
            interval +
            " intervals · Measured time only. Gaps indicate missing readings.",
        }}
        action={
          <select
            aria-label="Energy chart metric"
            value={metric}
            onChange={(e) => setMetric(e.target.value as Metric)}
          >
            <option value="Power">Power · W</option>
            <option value="Energy">Energy · Wh</option>
            <option value="Efficiency">Efficiency · MH/J</option>
          </select>
        }
      />
    </Suspense>
  );
}
function percentage(value: number, digits: number) {
  const limit = 10 ** -digits;
  if (value !== 0 && Math.abs(value) < limit)
    return (value < 0 ? "> −" : "< +") + limit.toFixed(digits) + "%";
  return (value > 0 ? "+" : "") + value.toFixed(digits) + "%";
}
function Difficulty({ days }: { days: string }) {
  const request = usePoll<Point[]>("public_data", 300, days);
  const data = difficultyHistory(request?.value ?? []);
  const values = data.flatMap((p) => (p.value == null ? [] : [p.value]));
  if (!values.length)
    return (
      <Empty>
        {request?.error
          ? "Difficulty history unavailable. Retrying…"
          : request?.value
            ? "No network readings for this period."
            : "Loading network history…"}
      </Empty>
    );
  const last = values.at(-1)!;
  const delta = (last / values[0] - 1) * 100;
  const compact = (n: number) =>
    n.toLocaleString("en-US", {
      notation: "compact",
      maximumSignificantDigits: 6,
    });
  return (
    <>
      <Numbers
        values={[
          ["Latest", compact(last)],
          ["Low", compact(Math.min(...values))],
          ["High", compact(Math.max(...values))],
          ["Change", values.length < 2 ? "—" : percentage(delta, 2)],
        ]}
      />
      <Suspense fallback={<Empty>Loading chart…</Empty>}>
        <Trend
          difficulty
          history={{
            data,
            title: "Network difficulty",
            unit: "",
            decimals: 0,
            hint: "8 h intervals · Change compares the first and last available readings.",
          }}
          action={
            <small>
              {request?.error ? "Cached · " : ""}
              {new Date(data.at(-1)!.t).toLocaleString("en-GB", {
                day: "2-digit",
                month: "short",
                hour: "2-digit",
                minute: "2-digit",
              })}
            </small>
          }
        />
      </Suspense>
      <Panel title="Recent intervals">
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th>Local time</th>
                <th>Difficulty</th>
                <th>Change</th>
              </tr>
            </thead>
            <tbody>
              {data
                .slice(-6)
                .reverse()
                .map((p, i) => {
                  const prev = data[data.length - i - 2]?.value;
                  const change =
                    prev && p.value ? (p.value / prev - 1) * 100 : null;
                  return (
                    <tr key={p.t}>
                      <td>
                        {new Date(p.t).toLocaleString("en-GB", {
                          day: "2-digit",
                          month: "short",
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                      </td>
                      <td>{fmt(p.value)}</td>
                      <td>{change == null ? "—" : percentage(change, 3)}</td>
                    </tr>
                  );
                })}
            </tbody>
          </table>
        </div>
      </Panel>
    </>
  );
}
export function Analytics({ race, macos }: { race?: Race; macos: boolean }) {
  const [tab, setTab] = useState("Performance");
  const [period, setPeriod] = useState("24h");
  const [filter, setFilter] = useState("All modes");
  const [tariff, setTariff] = useState(
    () => localStorage.getItem("power-price") ?? "",
  );
  const [days, setDays] = useState("7");
  const network = tab === "Difficulty";
  const request = usePoll<Dashboard>(
    "local_analytics",
    30,
    period,
    "",
    !network,
  );
  const rows = (request?.value?.sessions ?? []).filter(
    (r) => filter === "All modes" || mode(r) === filter,
  );
  const s = summary(rows);
  const share =
    race && race.networkHashrate > 0 ? s.avg / race.networkHashrate : 0;
  const perHour =
    share > 0 && share <= 1 && race && race.averageBlockTime > 0
      ? (3600 * share) / race.averageBlockTime
      : 0;
  const price = Number(tariff.replace(",", "."));
  const cost = (kwh: number) =>
    tariff.trim() && Number.isFinite(price) && price >= 0
      ? (price * kwh).toFixed(3)
      : "—";
  return (
    <>
      <section className="analyticTools">
        <Segments
          current={tab}
          onChange={setTab}
          options={["Performance", "Energy", "Probability", "Difficulty"]}
        />
        {network ? (
          <select
            aria-label="Difficulty period"
            value={days}
            onChange={(e) => setDays(e.target.value)}
          >
            {["7", "30", "90"].map((x) => (
              <option key={x} value={x}>
                {x} days
              </option>
            ))}
          </select>
        ) : (
          <div>
            <select
              aria-label="Mining mode filter"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            >
              {["All modes", ...devices].map((x) => (
                <option key={x}>{x}</option>
              ))}
            </select>
            <select
              aria-label="Time window"
              value={period}
              onChange={(e) => setPeriod(e.target.value)}
            >
              {["1h", "6h", "24h", "7d", "30d"].map((x) => (
                <option key={x}>{x}</option>
              ))}
            </select>
          </div>
        )}
      </section>
      {network ? (
        <Difficulty days={days} />
      ) : request?.error ? (
        <Empty>Local readings unavailable. Retrying…</Empty>
      ) : !request?.value ? (
        <Empty>Loading measurements…</Empty>
      ) : !rows.length ? (
        <Empty>No measured hashrate for this period and mode.</Empty>
      ) : (
        <>
          {tab === "Performance" && (
            <>
              <Numbers
                values={[
                  ["Average", pretty(s.avg)],
                  ["Minimum", pretty(s.low)],
                  ["Peak", pretty(s.high)],
                  ["Local finds", fmt(s.blocks)],
                ]}
              />
              <Panel
                title="Average by mode"
                action={<small>{fmt(sum(rows, (r) => r.count))} samples</small>}
              >
                {devices.map((x) => {
                  const selected = rows.filter((r) => mode(r) === x);
                  if (!selected.length) return null;
                  const v = summary(selected).avg;
                  return (
                    <div className="modeBar" key={x}>
                      <span>{x}</span>
                      <div>
                        <i
                          style={{
                            width: (100 * v) / Math.max(1, s.high) + "%",
                          }}
                        />
                      </div>
                      <b>{pretty(v)}</b>
                    </div>
                  );
                })}
              </Panel>
            </>
          )}
          {tab === "Energy" && (
            <>
              {s.seconds > 0 ? (
                <>
                  <Numbers
                    values={[
                      [
                        "Average power",
                        (s.joules / s.seconds).toFixed(1) + " W",
                      ],
                      ["Energy", (s.joules / 3600000).toFixed(4) + " kWh"],
                      ["Efficiency", s.eff.toFixed(2) + " MH/J"],
                      ["Metered time", duration(Math.round(s.seconds))],
                    ]}
                  />
                  <EnergyTrend snapshot={request.value} filter={filter} />
                  <Panel title="Component power">
                    <div className="rows">
                      <div className="pair">
                        {macos ? "CPU" : "CPU package"}
                        <b>{(s.cpu / s.seconds).toFixed(1)} W</b>
                      </div>
                      <div className="pair">
                        Selected GPUs<b>{(s.gpu / s.seconds).toFixed(1)} W</b>
                      </div>
                    </div>
                  </Panel>
                </>
              ) : (
                <Empty>
                  No paired energy readings. Energy charts require readable CPU
                  counters and power readings for all selected GPUs.
                </Empty>
              )}
              <Panel title="Electricity estimate">
                <div className="rows">
                  <label className="pair">
                    Price per kWh in your currency
                    <input
                      className="tariff"
                      inputMode="decimal"
                      placeholder="0.00"
                      value={tariff}
                      onChange={(e) => {
                        const v = e.target.value;
                        if (/^\d{0,7}([.,]\d{0,6})?$/.test(v)) {
                          setTariff(v);
                          localStorage.setItem("power-price", v);
                        }
                      }}
                    />
                  </label>
                  {s.seconds > 0 && (
                    <>
                      <div className="pair">
                        Metered cost<b>{cost(s.joules / 3600000)}</b>
                      </div>
                      <div className="pair">
                        1 h / 24 h / 30 days at this load
                        <b>
                          {[1, 24, 720]
                            .map((h) =>
                              cost(((s.joules / s.seconds) * h) / 1000),
                            )
                            .join(" / ")}
                        </b>
                      </div>
                    </>
                  )}
                  <small>
                    {macos && "Apple energy values are system estimates. "}Only
                    intervals with valid readings are included.{" "}
                    {macos ? "CPU" : "CPU package"}
                    and selected GPUs only. Wall power and other components are
                    excluded.
                  </small>
                </div>
              </Panel>
            </>
          )}
          {tab === "Probability" &&
            (perHour > 0 ? (
              <>
                <Numbers
                  values={[
                    ["Local average", pretty(s.avg)],
                    ["Network estimate", pretty(race!.networkHashrate)],
                    ["Network share", (share * 100).toPrecision(3) + "%"],
                    ["Mean wait", (1 / perHour).toPrecision(3) + " h"],
                  ]}
                />
                <Luck rows={rows} race={race!} />
                <Panel title="Chance of at least one block">
                  <div className="rows">
                    {[1, 6, 24, 168].map((h) => (
                      <div key={h} className="pair">
                        {h === 168
                          ? "7 days"
                          : h === 1
                            ? "1 hour"
                            : h + " hours"}
                        <b>{(-Math.expm1(-perHour * h) * 100).toFixed(3)}%</b>
                      </div>
                    ))}
                    <small>
                      Poisson estimate for continuous mining at the selected
                      average and current network conditions. Actual time
                      varies. Local finds do not guarantee payouts.
                    </small>
                  </div>
                </Panel>
              </>
            ) : (
              <Empty>
                Waiting for a valid network rate and block interval.
              </Empty>
            ))}
          <Panel
            title="Session comparison"
            action={
              <ExportCsv
                key={period + filter}
                period={period}
                filter={filter}
              />
            }
          >
            <div className="scroll">
              <table>
                <thead>
                  <tr>
                    <th>Started</th>
                    <th>Mode</th>
                    <th>Avg. rate</th>
                    <th>Peak GPU</th>
                    <th>Avg. GPU</th>
                    <th>Energy</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((r, i) => (
                    <tr key={i}>
                      <td>
                        {new Date(r.start * 1000).toLocaleString("en-GB", {
                          day: "2-digit",
                          month: "short",
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                      </td>
                      <td title={r.device}>{mode(r)}</td>
                      <td>{pretty(r.avg)}</td>
                      <td>{r.peak == null ? "—" : r.peak + " °C"}</td>
                      <td>{r.gpu == null ? "—" : r.gpu.toFixed(1) + " W"}</td>
                      <td>
                        {r.seconds
                          ? (
                              ((r.package ?? 0) + (r.graphics ?? 0)) /
                              3600
                            ).toFixed(2) + " Wh"
                          : "—"}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <small>
              {rows.length} {rows.length === 1 ? "session" : "sessions"} · Only
              samples inside the selected window count. Missing measurements are
              shown as —.
            </small>
          </Panel>
        </>
      )}
    </>
  );
}
