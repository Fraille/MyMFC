import { useState, useRef } from "react";
import { ChevronRight, Check, Minus } from "lucide-react";
import {
  METAL_ID,
  supportedGpu,
  clock,
  rate,
  coins,
  duration,
  fmt,
  type Account,
  type History,
  type Live,
  type Config,
  type Snapshot,
} from "./data";
import { Panel, Empty, Progress } from "./panels";
import type { estimate } from "./sync";

import { LocalChart, BlockRows } from "./LocalChart";
type Props = {
  live: Live;
  config: Config;
  gpu?: Snapshot["devices"][number];
  allReady: boolean;
  verification: string;
  privacy: boolean;
  payout: React.ReactNode;
  history?: History;
  wallet?: Account;
  progress: ReturnType<typeof estimate>;

  onHistory: () => void;
  onMining: () => void;
  onSettings: () => void;
};
function CheckRow({
  label,
  ok,
  value,
}: {
  label: string;
  ok: boolean;
  value: string;
}) {
  const Icon = ok ? Check : Minus;
  return (
    <div className="pair check">
      <Icon size={15} />
      {label}
      <b>{value}</b>
    </div>
  );
}
export function Overview({
  live: l,
  config: c,
  gpu,
  verification,
  allReady,
  privacy,
  payout,
  history,
  wallet,
  progress,

  onHistory,
  onMining,
  onSettings,
}: Props) {
  const [period, setPeriod] = useState("1h");
  const running = !["Idle", "Error"].includes(l.phase);
  const elapsed = duration(Math.floor(Date.now() / 1000) - l.started);
  const capable = gpu != null && supportedGpu(gpu);
  const ready =
    allReady &&
    verification === "Verified" &&
    c.address &&
    (c.cpu || (capable && c.gpu && gpu.temp != null && gpu.temp < c.limit));
  const dialog = useRef<HTMLDialogElement>(null);
  const account = useRef<HTMLDialogElement>(null);
  const units = BigInt(wallet?.balance || "0");
  const cents = (units + 5000000000n) / 10000000000n;
  const compact =
    units > 0n && units < 10000000000n
      ? "<0.01"
      : cents >= 1000000n
        ? (cents / 100n).toLocaleString("en-US", {
            notation: "compact",
            maximumFractionDigits: 2,
          })
        : Number(cents % 1000000n) / 100;
  const [speed, unit] = rate(l.rate).split(" ");
  const blocks = (history?.found ?? []).filter(
    (b) => b.at >= Date.now() / 1000 - parseInt(period) * 3600,
  );
  const recent = history?.rows.slice(0, 4) ?? [];
  function primary() {
    switch (l.phase) {
      case "Mining":
        return null;
      case "Recovering":
        return (
          <Panel
            title="Session recovery"
            cls="transition"
            action={<small>Retry {l.attempts} of 3</small>}
          >
            <div className="state-title">Retry in {l.retry_in}s</div>
            <p>
              {l.diagnosis}. Your session stays open. Cancel recovery to end it.
            </p>
            <button className="link" onClick={onMining}>
              Open logs <ChevronRight size={14} />
            </button>
          </Panel>
        );
      case "Synchronizing":
        return <Progress live={l} progress={progress} />;
      case "Idle":
        return (
          <Panel
            title="Mining readiness"
            cls="readiness"
            action={
              <button className="link" onClick={onSettings}>
                Settings <ChevronRight size={14} />
              </button>
            }
          >
            <div className="state-title">
              {ready ? "Ready to mine" : "Check setup"}
            </div>
            <div className="rows">
              <CheckRow
                label="Mining components"
                ok={verification === "Verified"}
                value={
                  verification === "Verified"
                    ? "Verified"
                    : verification === "Checking…"
                      ? verification
                      : "Review required"
                }
              />
              {(c.cpu || c.devices.hybrid) && (
                <CheckRow
                  label="CPU threads"
                  ok={c.threads > 0}
                  value={String(c.threads)}
                />
              )}
              {!c.cpu && (
                <>
                  <CheckRow
                    label={c.gpu === METAL_ID ? "Metal device" : "CUDA device"}
                    ok={!!c.gpu && capable}
                    value={
                      !c.gpu
                        ? "Select GPU"
                        : !gpu
                          ? "Unavailable"
                          : !capable
                            ? "Unsupported"
                            : "GPU " +
                              gpu.index +
                              " · " +
                              (c.schedule.enabled
                                ? "Scheduled"
                                : c.load + "% load")
                    }
                  />
                  <CheckRow
                    label="Temperature sensor"
                    ok={gpu?.temp != null && gpu.temp < c.limit}
                    value={
                      gpu?.temp == null
                        ? "Unavailable"
                        : gpu.temp >= c.limit
                          ? "Limit reached"
                          : "Stop at " + c.limit + " °C"
                    }
                  />
                </>
              )}
              {!c.cpu && c.devices.extra.length > 0 && (
                <CheckRow
                  label="GPU group"
                  ok={allReady}
                  value={
                    allReady
                      ? 1 + c.devices.extra.length + " ready"
                      : "Check setup"
                  }
                />
              )}
              <CheckRow
                label="Payout address"
                ok={!!c.address}
                value={c.address ? "Configured" : "Required"}
              />
            </div>
          </Panel>
        );
      default: {
        const message = {
          Preparing:
            "Checking the device and mining components before starting the local node.",
          Starting:
            l.diagnosis || "Waiting for a fresh mining hashrate sample.",
          Stopping: "Stopping the workers and saving session data.",
          Error:
            "Review the mining console and check your device and component settings before retrying.",
        }[l.phase];
        return (
          <Panel title="Mining engine" cls="transition">
            <div className="state-title">
              {l.phase === "Error" ? "Session failed" : l.phase + "…"}
            </div>
            <p>{message}</p>
            <button className="link" onClick={onMining}>
              Open console <ChevronRight size={14} />
            </button>
          </Panel>
        );
      }
    }
  }
  return (
    <>
      <div className="topNumbers">
        <button onClick={onHistory}>
          <span>Hashrate</span>
          <b title={rate(l.rate)}>
            {speed} <small>{unit}</small>
          </b>
        </button>
        <button onClick={onHistory}>
          <span>Session time</span>
          <b>{running ? elapsed : "—"}</b>
        </button>
        <button onClick={() => dialog.current?.showModal()}>
          <span>Blocks found</span>
          <b>{fmt(l.blocks)}</b>
        </button>
        <button onClick={() => account.current?.showModal()}>
          <span>Public balance</span>
          <b title={privacy ? undefined : coins(wallet?.balance)}>
            {privacy ? "••••" : wallet ? compact : "—"} <small>MFC</small>
          </b>
        </button>
      </div>
      {primary()}
      {["Idle", "Mining"].includes(l.phase) && (
        <LocalChart
          history={history}
          blocks={blocks}
          period={period}
          setPeriod={setPeriod}
          privacy={privacy}
        />
      )}
      <div className="twin">
        <Panel
          title="Block activity"
          action={
            <button
              className="link"
              onClick={() => dialog.current?.showModal()}
            >
              All blocks ↗
            </button>
          }
        >
          <BlockRows blocks={blocks.slice(0, 4)} compact privacy={privacy} />
        </Panel>
        <Panel
          title="Recent sessions"
          action={
            <button className="link" onClick={onHistory}>
              History →
            </button>
          }
        >
          {recent.length ? (
            <table>
              <thead>
                <tr>
                  <th>Started</th>
                  <th>Duration</th>
                  <th>Blocks</th>
                </tr>
              </thead>
              <tbody>
                {recent.map((r, i) => (
                  <tr key={i}>
                    <td title={r.gpu}>
                      {new Date(r.start * 1000).toLocaleDateString("en-GB", {
                        day: "2-digit",
                        month: "short",
                      })}
                      , {clock(r.start).slice(0, 5)}
                    </td>
                    <td>{duration(r.end - r.start)}</td>
                    <td>{r.blocks}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <Empty>No sessions yet.</Empty>
          )}
        </Panel>
      </div>
      <dialog ref={account}>
        <header>
          <h2>Public payout</h2>
          <button onClick={() => account.current?.close()}>Close</button>
        </header>
        <div className="rows">
          {payout}
          <div className="pair">
            Public balance<b>{privacy ? "••••" : coins(wallet?.balance)} MFC</b>
          </div>
          <div className="pair">
            Matched payouts
            <b>{privacy ? "••••" : coins(wallet?.rewards.total)} MFC</b>
          </div>
          <button onClick={onHistory}>Payout history</button>
        </div>
      </dialog>
      <dialog ref={dialog}>
        <header>
          <h2>Local blocks · {period}</h2>
          <button onClick={() => dialog.current?.close()}>Close</button>
        </header>
        <BlockRows blocks={blocks} privacy={privacy} />
        <p>
          Only timed observations are shown. Address payout matches are inferred
          from finalized deposits and may include other devices. A missing
          height means the parent could not be verified.
        </p>
      </dialog>
    </>
  );
}
