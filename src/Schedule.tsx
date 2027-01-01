import { useState } from "react";
import type { Config } from "./data";
import { Panel, Segments } from "./panels";
const labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
type Rule = Config["schedule"];
const invalid = (rule: Rule) =>
  rule.day === rule.night || rule.day < 0 || rule.night < 0;
export function Schedule({
  config,
  save,
}: {
  config: Config;
  save: (c: Config) => void;
}) {
  const [daily, setDaily] = useState(config.schedule);
  const [week, setWeek] = useState(config.week);
  const [index, select] = useState((new Date().getDay() + 6) % 7);
  const [copied, notify] = useState("");
  const weekly = week.enabled;
  const draft = weekly
    ? (week.days[index] ?? { ...daily, enabled: true })
    : daily;
  const badDay = week.days.findIndex((d) => d && invalid(d));
  const error = invalid(daily)
    ? "Every day"
    : badDay >= 0
      ? labels[badDay]
      : "";
  function set(rule: Rule | null) {
    notify("");
    if (!weekly) {
      if (rule) setDaily(rule);
      return;
    }
    setWeek({
      ...week,
      days: week.days.map((d, i) => (i === index ? rule : d)),
    });
  }
  function copy(group: string) {
    setWeek({
      ...week,
      days: week.days.map((d, i) =>
        group === "All" || (group === "Mon–Fri" ? i < 5 : i >= 5)
          ? { ...draft }
          : d,
      ),
    });
    notify(
      "Copied to " +
        (group === "All" ? "all days" : group) +
        ". Apply to save.",
    );
  }
  return (
    <Panel
      title="GPU schedule"
      cls="weeklyPanel"
      action={<small>Local time</small>}
    >
      <div className="rows">
        <label className="pair">
          Use schedule
          <input
            type="checkbox"
            checked={daily.enabled}
            onChange={(e) => setDaily({ ...daily, enabled: e.target.checked })}
          />
        </label>
        <div className="pair">
          Repeat
          <Segments
            current={weekly ? "Weekly" : "Every day"}
            options={["Every day", "Weekly"]}
            onChange={(v) => {
              notify("");
              setWeek({ ...week, enabled: v === "Weekly" });
            }}
          />
        </div>
        {weekly && (
          <>
            <div
              className="weekdays segments"
              role="group"
              aria-label="Day of week"
            >
              {labels.map((day, i) => (
                <button
                  key={day}
                  aria-pressed={index === i}
                  title={
                    week.days[i]
                      ? week.days[i]?.enabled
                        ? "Custom times"
                        : "Manual load"
                      : "Uses daily times"
                  }
                  onClick={() => {
                    select(i);
                    notify("");
                  }}
                >
                  {day}
                  <span className={week.days[i] ? "customDay" : ""} />
                </button>
              ))}
            </div>
            <div className="pair">
              <label className="dayManual">
                <input
                  type="checkbox"
                  checked={!draft.enabled}
                  onChange={(e) =>
                    set({ ...draft, enabled: !e.target.checked })
                  }
                />
                Manual load on {labels[index]}
              </label>
              {week.days[index] ? (
                <button className="link" onClick={() => set(null)}>
                  Reset day
                </button>
              ) : (
                <small>Daily times</small>
              )}
            </div>
          </>
        )}
        {!weekly || draft.enabled ? (
          <>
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
          </>
        ) : (
          <small>
            Uses the manual GPU load all day. Smart Mining can still lower it.
          </small>
        )}
        {weekly && (
          <div className="pair copyDays">
            Copy {labels[index]} to{" "}
            <div className="segments">
              {["Mon–Fri", "Sat–Sun", "All"].map((group) => (
                <button
                  key={group}
                  disabled={invalid(draft)}
                  onClick={() => copy(group)}
                >
                  {group}
                </button>
              ))}
            </div>
          </div>
        )}
        <small className={error ? "bad" : ""} role="status">
          {error
            ? error + " · Choose two different start times."
            : copied ||
              (!daily.enabled
                ? "Schedule off. Saved times stay available."
                : weekly
                  ? "Each day starts at midnight. Dots mark overrides. Only changes load during a session."
                  : "Only adjusts GPU workload during a session. Never starts mining.")}
        </small>
        <button
          disabled={!!error}
          onClick={() => {
            notify("");
            save({ ...config, schedule: daily, week });
          }}
        >
          Apply schedule
        </button>
      </div>
    </Panel>
  );
}
