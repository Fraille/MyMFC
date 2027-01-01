import type { ReactNode } from "react";
import { ChevronRight, ExternalLink } from "lucide-react";
import {
  METAL_ID,
  coins,
  duration,
  fmt,
  rate,
  short,
  type Block,
  type Card,
  type History,
  type Live,
  type Race,
} from "./data";
import { eta, type estimate } from "./sync";

export function Panel({
  title,
  action,
  children,
  cls = "",
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
  cls?: string;
}) {
  return (
    <section className={cls}>
      <header>
        <h2>{title}</h2>
        {action}
      </header>
      {children}
    </section>
  );
}
export function Metric({
  label,
  value,
  unit,
  hint,
}: {
  label: string;
  value: ReactNode;
  unit?: string;
  hint?: ReactNode;
}) {
  return (
    <div className="metric">
      <span>{label}</span>
      <strong>
        {value}
        {unit && <small>{unit}</small>}
      </strong>
      {hint}
    </div>
  );
}
export function Segments({
  options,
  current,
  onChange,
}: {
  options: string[];
  current: string;
  onChange: (v: string) => void;
}) {
  return (
    <div className="segments">
      {options.map((x) => (
        <button
          key={x}
          aria-pressed={current === x}
          onClick={() => onChange(x)}
        >
          {x}
        </button>
      ))}
    </div>
  );
}
export function Empty({ children }: { children: ReactNode }) {
  return <div className="empty">{children}</div>;
}
function Meter({ value, label }: { value: number; label: string }) {
  const percent = Math.max(0, Math.min(100, value));
  return (
    <div
      className="meter"
      role="meter"
      aria-label={label}
      aria-valuenow={Math.round(percent)}
    >
      <div style={{ width: percent + "%" }} />
    </div>
  );
}
export function Hardware({
  gpu: g,
  worker,
  error,
  limit,
}: {
  gpu?: Card;
  worker?: Live["workers"][number];
  error?: string | null;
  limit: number;
}) {
  return (
    <Panel
      cls="hardware"
      title="GPU monitor"
      action={g && <small className="mono">GPU {g.index}</small>}
    >
      {g ? (
        <>
          <div className="device">{g.name}</div>
          {worker && (
            <div className="pair cardRate">
              <span>
                {worker.load ? worker.load + "% load" : "Waiting"}
                {worker.reason ? " · " + worker.reason : ""}
              </span>
              <b>{rate(worker.rate)}</b>
            </div>
          )}
          <div className="sensors">
            <Metric
              label="Temperature"
              value={
                <span className={(g.temp ?? 0) >= limit ? "bad" : ""}>
                  {g.temp ?? "—"}
                </span>
              }
              unit={g.temp == null ? "" : "°C"}
            />
            {g.uuid === METAL_ID ? (
              <Metric label="Stop limit" value={limit} unit="°C" />
            ) : (
              <Metric
                label="Power draw"
                value={g.watts?.toFixed(1) ?? "—"}
                unit={g.watts == null ? "" : "W"}
              />
            )}
          </div>
          <div className="gauge">
            <div className="pair">
              GPU utilization
              <b>{g.usage == null ? "Unavailable" : g.usage + "%"}</b>
            </div>
            {g.usage != null && (
              <Meter label="GPU utilization" value={g.usage} />
            )}
          </div>
          {g.uuid === METAL_ID ? (
            <div className="pair">
              GPU unified memory
              <b>
                {g.used == null
                  ? "Unavailable"
                  : (g.used / 1024).toFixed(2) + " GiB"}
              </b>
            </div>
          ) : (
            <div className="gauge">
              <div className="pair">
                VRAM
                <b>
                  {g.used != null && g.total
                    ? (g.used / 1024).toFixed(1) +
                      " / " +
                      (g.total / 1024).toFixed(1) +
                      " GiB"
                    : "Unavailable"}
                </b>
              </div>
              {g.total != null && g.total > 0 && g.used != null && (
                <Meter label="VRAM used" value={(100 * g.used) / g.total} />
              )}
            </div>
          )}
        </>
      ) : (
        <Empty>{error ?? "Reading GPU sensors…"}</Empty>
      )}
    </Panel>
  );
}

export function NodePanel({ live: l, ok }: { live: Live; ok: boolean }) {
  return (
    <Panel
      title="Local node"
      action={
        <small>
          {!l.node ? "Stopped" : l.phase === "Mining" ? "Synced" : l.phase}
        </small>
      }
    >
      <div className="rows">
        {l.node && (
          <>
            <div className="pair">
              Height
              <b>
                {fmt(l.height)}
                {l.target ? " / " + fmt(l.target) : ""}
              </b>
            </div>
            <div className="pair">
              Connected peers<b>{fmt(l.peers)}</b>
            </div>
          </>
        )}
        <div className="pair">
          Mining components<b>{ok ? "Verified" : "Check required"}</b>
        </div>
      </div>
    </Panel>
  );
}
export function Progress({
  live: l,
  progress,
}: {
  live: Live;
  progress: ReturnType<typeof estimate>;
}) {
  const total = l.target ?? 0;
  const height = l.height ?? 0;
  const percent = total > 0 ? Math.min(100, (height * 100) / total) : null;
  const remaining = Math.max(0, total - height);
  const status = !l.peers
    ? "Waiting for peers"
    : !total
      ? "Waiting for network height"
      : !remaining
        ? "Checking Mainnet reference"
        : !progress
          ? "Measuring speed"
          : !progress.speed
            ? "Waiting for blocks"
            : progress.seconds
              ? eta(progress.seconds)
              : "Checking height";
  return (
    <Panel
      cls="sync"
      title="Node synchronization"
      action={<small>{fmt(l.peers)} peers</small>}
    >
      {percent != null ? (
        <>
          <div className="reading">
            {(Math.floor(percent * 10) / 10).toFixed(1)}
            <span>%</span>
          </div>
          <div className="pair">
            <b>
              {fmt(height)} / {fmt(total)}
            </b>
            <span>blocks</span>
          </div>
          <Meter label="Synchronization" value={percent} />
          <div className="sync-stats">
            <Metric label="Remaining" value={fmt(remaining)} />
            {progress && (
              <Metric
                label="Blocks / sec"
                value={progress.speed.toLocaleString("en-US", {
                  maximumFractionDigits: 1,
                })}
              />
            )}
            <Metric label="Est. time left" value={status} />
          </div>
          <small>Mining starts automatically once the node is ready.</small>
        </>
      ) : (
        <Empty>{status}</Empty>
      )}
    </Panel>
  );
}
export function Sessions({
  history,
  more,
}: {
  history?: History;
  more?: () => void;
}) {
  const rows = history?.rows ?? [];
  return (
    <Panel
      title={more ? "Recent sessions" : "Mining sessions"}

      action={
        more && (
          <button className="link" onClick={more}>
            View history <ChevronRight size={14} />
          </button>
        )
      }
    >
      {rows.length ? (
        <div className={more ? "scroll recent" : "scroll"}>
          <table>
            <thead>
              <tr>
                <th>Started</th>
                <th>Duration</th>
                <th>Avg. rate</th>
                <th>Blocks</th>
                {!more && (
                  <>
                    <th>Peak °C</th>
                    <th>Payout</th>
                  </>
                )}
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {rows.slice(0, more ? 3 : 200).map((r, i) => (
                <tr key={i}>
                  <td title={r.gpu}>
                    {new Date(r.start * 1000).toLocaleString("en-GB", {
                      day: "2-digit",
                      month: "short",
                      hour: "2-digit",
                      minute: "2-digit",
                    })}
                  </td>
                  <td>{duration(r.end - r.start)}</td>
                  <td>
                    {!more && r.devices && r.devices.length > 1 ? (
                      <details className="deviceHistory">
                        <summary>{rate(r.rate)}</summary>
                        {r.devices.map((w, j) => (
                          <div key={j}>
                            {w.label} · {rate(w.rate)}
                            {w.peak ? " · " + w.peak + " °C" : ""}
                          </div>
                        ))}
                      </details>
                    ) : (
                      rate(r.rate)
                    )}
                  </td>
                  <td>{r.blocks}</td>
                  {!more && (
                    <>
                      <td>{r.peak || "—"}</td>
                      <td title={r.address}>{short(r.address)}</td>
                    </>
                  )}
                  <td className={r.outcome === "Active" ? "accent" : ""}>
                    {r.outcome}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <Empty>No mining sessions recorded.</Empty>
      )}
    </Panel>
  );
}
export function Leaderboard({
  race: r,
  address,
}: {
  race?: Race;
  address: string;
}) {
  return (
    <Panel
      title="Mining Race"

      action={
        r && (
          <span className="muted">
            {r.minerCount} winning addresses · {fmt(r.blocks)} blocks
          </span>
        )
      }
    >
      {!r ? (
        <Empty>Waiting for Mainnet data</Empty>
      ) : (
        <div className="scroll">
          <table>
            <thead>
              <tr>
                <th>Rank</th>
                <th>Payout address</th>
                <th>Blocks</th>
                <th>Share</th>
                <th>Est. hashrate</th>
                <th>Balance (MFC)</th>
              </tr>
            </thead>
            <tbody>
              {r.miners.map((m, i) => (
                <tr
                  key={m.address}
                  className={m.address === address ? "selected" : ""}
                >
                  <td>{i + 1}</td>
                  <td className="mono" title={m.address}>
                    {short(m.address)} {m.address === address ? "· You" : ""}
                  </td>
                  <td>{fmt(m.blocks)}</td>
                  <td>{m.share}%</td>
                  <td>{rate(m.estimatedHashrate)}</td>
                  <td>{coins(m.balance)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </Panel>
  );
}
export function Latest({
  blocks,
  open,
}: {
  blocks?: Block[];
  open: () => void;
}) {
  return (
    <Panel
      title="Latest finalized blocks"

      action={
        <button className="link" onClick={open}>
          Explorer <ExternalLink size={13} />
        </button>
      }
    >
      <div className="scroll">
        {blocks?.length ? (
          <table>
            <tbody>
              {blocks.map((b) => (
                <tr key={b.hash}>
                  <td>#{fmt(b.number)}</td>
                  <td className="mono">{short(b.hash)}</td>
                  <td>{new Date(b.timestamp).toLocaleString()}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : (
          <Empty>Waiting for finalized blocks</Empty>
        )}
      </div>
    </Panel>
  );
}
