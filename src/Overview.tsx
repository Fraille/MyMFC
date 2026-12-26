import { lazy, Suspense, useState, type ReactNode } from "react";
import { ChevronRight, Check, Minus } from "lucide-react";
import {
  coins,
  duration,
  fmt,
  type Account,
  type History,
  type Live,
  type Config,
  type Snapshot,
} from "./data";
import { Panel, Metric, Sessions, Segments, Empty, Progress } from "./panels";
import type { estimate } from "./sync";

const Trend = lazy(() => import("./Trend"));
type Props = {
  live: Live;
  config: Config;
  gpu?: Snapshot["devices"][number];
  verification: string;
  hardware: ReactNode;
  history?: History;
  wallet?: Account;
  progress: ReturnType<typeof estimate>;
  payout: ReactNode;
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
  hardware,
  history,
  wallet,
  progress,
  payout,
  onHistory,
  onMining,
  onSettings,
}: Props) {
  const [period, setPeriod] = useState("1h");
  const running = !["Idle", "Error"].includes(l.phase);
  const elapsed = duration(Math.floor(Date.now() / 1000) - l.started);
  const capable = gpu != null && Number(gpu.compute) >= 7.5;
  const ready =
    verification === "Verified" &&
    c.address &&
    (c.cpu || (capable && c.gpu && gpu.temp != null && gpu.temp < c.limit));
  const recent = history?.rows.length;
  function primary() {
    switch (l.phase) {
      case "Mining":
        return (
          <Suspense fallback={<Empty>Loading chart…</Empty>}>
            <Trend
              local
              hours={parseInt(period)}
              current={l.rate}
              points={history?.points}
              action={
                <Segments
                  current={period}
                  options={["1h", "6h", "24h"]}
                  onChange={setPeriod}
                />
              }
            />
          </Suspense>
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
              {c.cpu ? (
                <CheckRow
                  label="CPU threads"
                  ok={c.threads > 0}
                  value={String(c.threads)}
                />
              ) : (
                <>
                  <CheckRow
                    label="CUDA device"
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
          Starting: "Waiting for a fresh mining hashrate sample.",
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
      <div className="split overview-top">
        {primary()}
        {hardware}
      </div>
      <section className="metrics summary">
        {running ? (
          <>
            <Metric label="Session uptime" value={elapsed} />
            <Metric label="Blocks found" value={fmt(l.blocks)} />
          </>
        ) : null}
        {c.address ? (
          <>
            <Metric
              label="Matched payouts"
              value={wallet ? coins(wallet.rewards.total) : "—"}
              unit="MFC"
            />
            <Metric
              label="Public balance"
              value={wallet ? coins(wallet.balance) : "—"}
              unit="MFC"
            />
          </>
        ) : (
          <div className="missing">
            A public Mainnet address is required for solo mining.
          </div>
        )}
      </section>
      <div className="account-line">
        <span>Public payout</span>
        {payout}
      </div>
      {recent ? <Sessions history={history} more={onHistory} /> : null}
    </>
  );
}
