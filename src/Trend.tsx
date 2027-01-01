import { memo, type ReactNode } from "react";
import { type Point, clock, rate } from "./data";
import { Panel, Empty } from "./panels";
import {
  LineChart,
  Line,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

type Props = {
  history?: {
    title: string;
    unit: string;
    decimals: number;
    hint: string;
    data: { t: number; value: number | null; seconds?: number }[];
  };
  local?: boolean;
  points?: Point[];
  difficulty?: boolean;
  action?: ReactNode;
  error?: string;
  current?: number | null;
  hours?: number;
};

const ticks = { fill: "#a0a0a0", fontSize: 11 };
const date = (n: number) =>
  new Date(n).toLocaleDateString("en-US", { month: "short", day: "numeric" });
const number = Intl.NumberFormat("en-US", {
  notation: "compact",
  maximumFractionDigits: 2,
});
export default memo(function Trend({
  local,
  history,
  points,
  difficulty = false,
  action,
  error,
  current,
  hours = 24,
}: Props) {
  const label = (n: number) =>
    history
      ? difficulty
        ? n.toLocaleString("en-US")
        : n.toFixed(precision) + " " + history.unit
      : difficulty
        ? number.format(n)
        : rate(n);
  const data: { t: number; value: number | null; seconds?: number }[] =
    history?.data ?? [];
  const since = Date.now() - hours * 3600000;
  for (const p of history ? [] : (points ?? [])) {
    const t = typeof p.at === "number" ? p.at * 1000 : Date.parse(p.at + "Z");
    if (local && t < since) continue;
    const prev = data.at(-1);
    if (local && prev && t - prev.t > 60000)
      data.push({ t: prev.t + 60000, value: null });
    data.push({ t, value: difficulty ? Number(p.difficulty) : p.hashrate });
  }
  const values = data.flatMap((p) => (p.value == null ? [] : [p.value]));
  const high = Math.max(...values),
    low = Math.min(...values);
  const unit =
    high >= 1e12 ? "TH/s" : high >= 1e9 ? "GH/s" : high >= 1e6 ? "MH/s" : "H/s";
  const divisor =
    high >= 1e12 ? 1e12 : high >= 1e9 ? 1e9 : high >= 1e6 ? 1e6 : 1;
  const digits = Math.min(
    4,
    Math.max(
      1,
      Math.ceil(-Math.log10((high - low || high || 1) / divisor / 5)),
    ),
  );
  const precision = Math.max(
    history?.decimals ?? 0,
    Math.min(5, Math.ceil(-Math.log10((high - low || 1) / 5))),
  );
  const axis = (n: number) =>
    history
      ? difficulty
        ? Intl.NumberFormat("en-US", {
            notation: "compact",
            maximumSignificantDigits: 6,
          }).format(n)
        : n.toFixed(precision) + " " + history.unit
      : difficulty
        ? number.format(n)
        : (n / divisor).toFixed(digits) + " " + unit;
  const isolated = data.some(
    (p, i) =>
      p.value != null &&
      data[i - 1]?.value == null &&
      data[i + 1]?.value == null,
  );
  const reading = history
    ? undefined
    : local
      ? current != null
        ? rate(current)
        : undefined
      : data.length
        ? label(data.at(-1)!.value!)
        : undefined;
  const [value, displayUnit] = reading?.split(" ") ?? [];
  return (
    <Panel
      cls="trend"
      title={
        history
          ? history.title
          : local
            ? current == null
              ? "Hashrate history"
              : "Local hashrate"
            : difficulty
              ? "Difficulty"
              : "Network hashrate"
      }
      action={action}
    >
      {reading && (
        <div className="reading">
          {value}
          <span>{displayUnit}</span>
          {!local && (
            <small>
              {error
                ? "Cached"
                : difficulty
                  ? "Latest interval"
                  : "Estimated · 8h interval"}
            </small>
          )}
        </div>
      )}
      {data.length ? (
        <div className="plot">
          <ResponsiveContainer width="100%" height="100%" minWidth={0}>
            <LineChart
              data={data}
              margin={{ left: 0, right: 26, top: 8, bottom: 0 }}
            >
              <CartesianGrid
                vertical={false}
                stroke="#292929"
                strokeDasharray="3 4"
              />
              <XAxis
                type="number"
                dataKey="t"
                domain={["dataMin", "dataMax"]}
                tickFormatter={(n) =>
                  local ||
                  (history &&
                    data.length &&
                    data.at(-1)!.t - data[0].t < 86400000)
                    ? clock(n / 1000).slice(0, 5)
                    : date(n)
                }
                tickLine={false}
                axisLine={false}
                tick={ticks}
                minTickGap={32}
                dy={6}
              />
              <YAxis
                domain={
                  history && high === low && high > 0
                    ? [low * 0.95, high * 1.05]
                    : ["auto", "auto"]
                }
                tickCount={5}
                tickFormatter={axis}
                width={history ? 98 : digits > 2 ? 102 : 88}
                axisLine={false}
                tickLine={false}
                tickMargin={10}
                tick={ticks}
              />
              <Tooltip
                isAnimationActive={false}
                cursor={{ stroke: "#666" }}
                contentStyle={{
                  background: "#111",
                  border: "1px solid #373737",
                  borderRadius: 3,
                }}
                labelFormatter={(v) => new Date(Number(v)).toLocaleString()}
                formatter={(n, _, item) => [
                  label(Number(n)),
                  history
                    ? item.payload.seconds
                      ? Math.round(item.payload.seconds) + " s measured"
                      : "Difficulty"
                    : difficulty
                      ? "Difficulty"
                      : local
                        ? "Minute average"
                        : "Est. hashrate",
                ]}
              />
              <Line
                type="linear"
                dataKey="value"
                stroke="#2fe0e8"
                strokeWidth={1.65}
                dot={
                  isolated
                    ? ({ cx, cy, index }) => {
                        const single =
                          data[index - 1]?.value == null &&
                          data[index + 1]?.value == null;
                        return single && cy != null ? (
                          <circle
                            key={index}
                            cx={cx}
                            cy={cy}
                            r={2.5}
                            fill="#2fe0e8"
                          />
                        ) : (
                          <g key={index} />
                        );
                      }
                    : false
                }
                activeDot={{ r: 3, stroke: "#080808" }}
                isAnimationActive={false}
              />
            </LineChart>
          </ResponsiveContainer>
        </div>
      ) : (
        <Empty>
          {error ||
            (local ? "Collecting minute averages…" : "Loading analytics…")}
        </Empty>
      )}
      {history && <small>{history.hint}</small>}
    </Panel>
  );
});
