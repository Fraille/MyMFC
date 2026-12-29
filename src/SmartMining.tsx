import { useState } from "react";
import type { Config } from "./data";
import { Panel } from "./panels";

const profiles = [
  { name: "Silent", active: 25, minutes: 5, margin: 15 },
  { name: "Balanced", active: 50, minutes: 3, margin: 10 },
  { name: "Performance", active: 75, minutes: 1, margin: 5 },
];
export function SmartMining({
  linux,
  macos,
  config,
  save,
}: {
  linux: boolean;
  macos: boolean;
  config: Config;
  save: (c: Config) => void;
}) {
  const [draft, set] = useState(config.smart);
  const profile = profiles.find(
    (p) =>
      p.active === draft.active &&
      p.minutes === draft.minutes &&
      p.margin === draft.margin,
  );
  const current = config.smart;
  const changed = (Object.keys(current) as (keyof typeof current)[]).some(
    (k) => current[k] !== draft[k],
  );
  return (
    <Panel
      title="Smart Mining"
      cls="smartMining"
      action={<small>{current.enabled ? "Enabled" : "Off"}</small>}
    >
      <div className="rows">
        <label className="pair">
          Adapt GPU workload
          <input
            type="checkbox"
            checked={draft.enabled}
            onChange={(e) => set({ ...draft, enabled: e.target.checked })}
          />
        </label>
        {draft.enabled && (
          <>
            <div className="pair">
              <span>Profile</span>
              <div className="segments">
                {profiles.map((p) => (
                  <button
                    key={p.name}
                    aria-pressed={profile === p}
                    onClick={() =>
                      set({
                        enabled: true,
                        active: p.active,
                        minutes: p.minutes,
                        margin: p.margin,
                      })
                    }
                  >
                    {p.name}
                  </button>
                ))}
                {!profile && <small>Custom</small>}
              </div>
            </div>
            <label className="pair">
              While using this {macos ? "Mac" : "PC"}
              <select
                value={draft.active}
                onChange={(e) =>
                  set({ ...draft, active: Number(e.target.value) })
                }
              >
                {[25, 50, 75, 100].map((n) => (
                  <option key={n} value={n}>
                    {n}% maximum
                  </option>
                ))}
              </select>
            </label>
            <label className="pair">
              Return to base load after
              <select
                value={draft.minutes}
                onChange={(e) =>
                  set({ ...draft, minutes: Number(e.target.value) })
                }
              >
                {Array.from({ length: 30 }, (_, i) => (
                  <option key={i} value={i + 1}>
                    {i + 1} min idle
                  </option>
                ))}
              </select>
            </label>
            <label className="pair">
              Start cooling at
              <select
                value={draft.margin}
                onChange={(e) =>
                  set({ ...draft, margin: Number(e.target.value) })
                }
              >
                {Array.from({ length: 16 }, (_, i) => (
                  <option key={i} value={i + 5}>
                    {config.limit - i - 5} °C
                  </option>
                ))}
              </select>
            </label>
          </>
        )}
        <small>
          {draft.enabled
            ? "Cooling lowers load in 25-point steps. The cooling threshold follows your safety limit, currently " +
              config.limit +
              " °C. " +
              (macos
                ? "macOS reports time since the last input. If unavailable, the active-use limit applies."
                : linux
                  ? "If desktop idle time is unavailable, the PC use limit stays in effect."
                  : "Windows provides idle time only.")
            : "Reduce GPU load during computer use or when the GPU heats up. Manual load or the schedule sets the maximum."}
        </small>
        {(changed || draft.enabled) && (
          <button
            disabled={!changed}
            onClick={() => save({ ...config, smart: draft })}
          >
            Apply Smart Mining
          </button>
        )}
      </div>
    </Panel>
  );
}
