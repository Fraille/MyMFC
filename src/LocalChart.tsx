import { useState } from "react";
import { clock, coins, fmt, rate, type History, type FoundBlock } from "./data";
import { Segments, Empty } from "./panels";
export function markerStatus(b: FoundBlock) {
  return b.matchAmount ? "Payout match" : b.height ? "Unverified" : "Observed";
}
export function BlockRows({
  blocks,
  compact = false,
  privacy,
}: {
  blocks: FoundBlock[];
  compact?: boolean;
  privacy: boolean;
}) {
  if (!blocks.length)
    return <Empty>No local blocks recorded in this period.</Empty>;
  return (
    <div className="scroll">
      <table>
        <thead>
          <tr>
            <th>Time</th>
            <th>Block</th>
            <th>Status</th>
            {!compact && (
              <>
                <th>Hashrate</th>
                <th>Matched MFC</th>
              </>
            )}
          </tr>
        </thead>
        <tbody>
          {blocks.map((b, i) => (
            <tr key={i}>
              <td title={new Date(b.at * 1000).toLocaleString()}>
                {clock(b.at)}
              </td>
              <td>{b.height ? "#" + fmt(b.height) : "—"}</td>
              <td>
                <i className={"diamond " + (b.matchAmount ? "paid" : "")} />
                {markerStatus(b)}
              </td>
              {!compact && (
                <>
                  <td>{rate(b.rate)}</td>
                  <td>
                    {privacy ? "••••" : coins(b.matchAmount ?? undefined)}
                  </td>
                </>
              )}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
export function LocalChart({
  history,
  period,
  setPeriod,
  blocks,
  privacy,
}: {
  history?: History;
  period: string;
  setPeriod: (s: string) => void;
  blocks: FoundBlock[];
  privacy: boolean;
}) {
  const [metric, choose] = useState("Hashrate");
  const [focus, setFocus] = useState<number | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const since = Math.floor(Date.now() / 1000) - parseInt(period) * 3600;
  const points = (
    metric === "Hashrate"
      ? (history?.points ?? []).map((p) => ({
          at: Number(p.at),
          value: p.hashrate,
        }))
      : (history?.sensors ?? []).map((p) => ({
          at: p.at,
          value: metric === "Temperature" ? p.temp : p.watts,
        }))
  ).flatMap((p) =>
    p.at >= since && p.value != null ? [{ at: p.at, value: p.value }] : [],
  );
  const values = points.map((p) => p.value);
  const low = Math.min(...values),
    high = Math.max(...values),
    avg = values.reduce((v, x) => v + x, 0) / values.length;
  const format = (v: number) =>
    metric === "Hashrate"
      ? rate(Math.round(v))
      : v.toFixed(1) + (metric === "Temperature" ? " °C" : " W");
  const span = Math.max(high - low, high * 0.02, 1) * 1.25;
  const mid = Math.max(span / 2, (high + low) / 2);
  const end = Math.floor(Date.now() / 1000);
  const x = (at: number) => (100 * (at - since)) / (end - since);
  const y = (v: number) => 50 - (92 * (v - mid)) / span;
  const path = points
    .map(
      (p, i) =>
        (!i || p.at - points[i - 1].at > 60 ? "M" : "L") +
        x(p.at) +
        "," +
        y(p.value),
    )
    .join(" ");
  const groups: FoundBlock[][] = [];
  for (const block of blocks) {
    const last = groups.at(-1);
    if (last && x(last[0].at) - x(block.at) < 6) last.push(block);
    else groups.push([block]);
  }
  const selected = groups.find((g) => g[0].at === focus);
  const nearest =
    hover == null
      ? undefined
      : points.reduce<(typeof points)[number] | undefined>(
          (a, b) =>
            !a || Math.abs(x(b.at) - hover) < Math.abs(x(a.at) - hover) ? b : a,
          undefined,
        );
  return (
    <section className="localChart">
      <header>
        <Segments
          options={["Hashrate", "Temperature", "Power"]}
          current={metric}
          onChange={choose}
        />
        <Segments
          current={period}
          options={["1h", "6h", "24h"]}
          onChange={(s) => {
            setFocus(null);
            setPeriod(s);
          }}
        />
      </header>
      {metric !== "Hashrate" && (
        <small>
          {metric === "Temperature"
            ? "Highest selected GPU temperature, averaged per minute"
            : "Combined GPU power, excluding CPU and system power"}
        </small>
      )}
      {points.length || blocks.length ? (
        <div
          className="scope"
          onMouseLeave={() => {
            setHover(null);
            setFocus(null);
          }}
          onMouseMove={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            setHover((100 * (e.clientX - r.left)) / r.width);
          }}
        >
          {points.length > 0 &&
            [0, 1, 2, 3, 4].map((n) => (
              <div key={n} className="rule" style={{ top: 4 + 23 * n + "%" }}>
                <span>{format(mid + (span * (2 - n)) / 4)}</span>
              </div>
            ))}
          <svg viewBox="0 0 100 100" preserveAspectRatio="none">
            {points.length > 0 && (
              <line
                x1="0"
                y1={y(avg)}
                x2="100"
                y2={y(avg)}
                stroke="#969b9e"
                strokeDasharray="4 5"
                vectorEffect="non-scaling-stroke"
              />
            )}
            <path
              className="trace"
              d={path}
              stroke="#2fe0e8"
              strokeWidth="1.6"
              vectorEffect="non-scaling-stroke"
              fill="none"
            />
          </svg>
          {points.map((p, i) =>
            (!i || p.at - points[i - 1].at > 60) &&
            (!points[i + 1] || points[i + 1].at - p.at > 60) ? (
              <i
                className="sampleDot"
                key={p.at}
                style={{ left: x(p.at) + "%", top: y(p.value) + "%" }}
              />
            ) : null,
          )}
          {[0, 1, 2, 3, 4].map((n) => (
            <small className="axisTime" key={n} style={{ left: 25 * n + "%" }}>
              {clock(since + (n * (end - since)) / 4).slice(0, 5)}
            </small>
          ))}
          {groups.map((g) => {
            const b = g[0];
            const p = points.find((p) => b.at >= p.at && b.at < p.at + 60);
            return (
              <button
                key={b.at}
                className="eventLine"
                aria-label={"Local block " + clock(b.at)}
                style={{ left: x(b.at) + "%" }}
                onMouseEnter={() => setFocus(b.at)}
                onMouseLeave={() => setFocus(null)}
                onFocus={() => setFocus(b.at)}
                onBlur={() => setFocus(null)}
                onClick={() => setFocus(b.at)}
                onKeyDown={(e) => {
                  if (e.key === "Escape") setFocus(null);
                }}
              >
                <small>
                  {g.length > 1
                    ? g.length + " blocks"
                    : clock(b.at).slice(0, 5)}
                </small>
                <i
                  style={{
                    position: "absolute",
                    top: p ? y(p.value) + "%" : "50%",
                    translate: "0 -50%",
                  }}
                  className={
                    "diamond " + (g.some((v) => v.matchAmount) ? "paid" : "")
                  }
                />
              </button>
            );
          })}
          {selected ? (
            <div
              className="chartHint"
              style={{
                left:
                  "clamp(0px, " +
                  x(selected[0].at) +
                  "% - 100px, 100% - 220px)",
              }}
            >
              {selected.slice(0, 3).map((b, i) => (
                <div key={i}>
                  <b>
                    {b.height ? "#" + fmt(b.height) : "Local block"} ·{" "}
                    {clock(b.at)}
                  </b>
                  <br />
                  {markerStatus(b)} · {rate(b.rate)}
                  <br />
                  Reward{" "}
                  {privacy
                    ? "••••"
                    : b.matchAmount
                      ? coins(b.matchAmount) + " MFC (address)"
                      : "unverified"}
                </div>
              ))}
              {selected.length > 3 && "See all blocks below"}
            </div>
          ) : nearest &&
            hover != null &&
            Math.abs(x(nearest.at) - hover) < 4 ? (
            <div
              className="chartHint"
              style={{
                left: hover > 50 ? 0 : "auto",
                right: hover > 50 ? "auto" : 0,
              }}
            >
              {clock(nearest.at)} · {format(nearest.value)}
            </div>
          ) : null}
        </div>
      ) : (
        <Empty>
          No {metric.toLowerCase()} samples in the last {period}.
        </Empty>
      )}
      <div className="chartSummary">
        {["Min", "Avg", "Max", "Blocks"].map((name, i) => (
          <span key={name}>
            {name}{" "}
            <b>
              {i === 3
                ? blocks.length
                : values.length
                  ? format([low, avg, high][i])
                  : "—"}
            </b>
          </span>
        ))}
      </div>
      {blocks.length > 0 && (
        <small className="legend">
          <i className="diamond" /> Local observation{" "}
          <i className="diamond paid" /> Address payout match
        </small>
      )}
    </section>
  );
}
