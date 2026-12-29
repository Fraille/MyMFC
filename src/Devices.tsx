import { METAL_ID, type Config, type Snapshot, rate } from "./data";
import { Panel, Hardware } from "./panels";
export const ids = (c: Config) =>
  c.cpu ? [] : [c.gpu, ...c.devices.extra].filter(Boolean);
export const combined = (c: Config) =>
  !c.cpu && (c.devices.hybrid || c.devices.extra.length > 0);
export const mode = (c: Config) =>
  c.cpu ? "CPU" : c.devices.hybrid ? "Hybrid" : "GPU";
export function switchMode(c: Config, v: string, capacity: number): Config {
  return {
    ...c,
    cpu: v === "CPU",
    devices: { ...c.devices, hybrid: v === "Hybrid" },
    threads: Math.min(c.threads, capacity),
  };
}
type Info = { c: Config; snap: Snapshot };
const card = (s: Snapshot, id: string) => s.devices.find((g) => g.uuid === id);
const label = (s: Snapshot, id: string) =>
  id === "cpu"
    ? "CPU"
    : card(s, id)
      ? "GPU " + card(s, id)?.index
      : "GPU …" + id.slice(-6);
export function GpuPicker({
  c,
  snap,
  save,
  active = false,
}: { save: (next: Config) => void; active?: boolean } & Info) {
  const chosen = ids(c);
  const extras = c.devices.extra;
  const other = [
    ...new Set([...snap.devices.map((d) => d.uuid), ...extras]),
  ].filter((id) => id !== c.gpu);
  return (
    <>
      <label className="pair">
        GPU
        <select
          aria-label="GPU"
          value={c.gpu}
          disabled={active}
          onChange={(e) => {
            const gpu = e.target.value;
            const rest = gpu ? extras.map((x) => (x === gpu ? c.gpu : x)) : [];
            save({ ...c, gpu, devices: { ...c.devices, extra: rest } });
          }}
        >
          <option value="">Select device</option>
          {c.gpu && !card(snap, c.gpu) && (
            <option value={c.gpu}>Unavailable · …{c.gpu.slice(-6)}</option>
          )}
          {snap.devices.map((g) => (
            <option key={g.uuid} value={g.uuid}>
              {g.index} · {g.name}
            </option>
          ))}
        </select>
      </label>
      {!!c.gpu &&
        other.map((id) => (
          <label className="pair extraCard" key={id}>
            <span>
              {label(snap, id)} ·{" "}
              {card(snap, id)?.name.replace("NVIDIA GeForce ", "") ??
                "Unavailable"}
            </span>
            <input
              type="checkbox"
              aria-label={"Include " + label(snap, id)}
              checked={extras.includes(id)}
              disabled={active}
              onChange={(e) =>
                save({
                  ...c,
                  devices: {
                    ...c.devices,
                    extra: e.target.checked
                      ? [...extras, id]
                      : extras.filter((x) => x !== id),
                  },
                })
              }
            />
          </label>
        ))}
      {(chosen.length > 1 || chosen.some((id) => c.devices.caps[id] < 100)) && (
        <div className="deviceCaps">
          {chosen.map((id) => (
            <label key={id} className="pair">
              {label(snap, id)} limit
              <select
                value={c.devices.caps[id] ?? 100}
                onChange={(e) =>
                  save({
                    ...c,
                    devices: {
                      ...c.devices,
                      caps: { ...c.devices.caps, [id]: Number(e.target.value) },
                    },
                  })
                }
              >
                {[25, 50, 75, 100].map((v) => (
                  <option key={v} value={v}>
                    {v}%
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
      )}
    </>
  );
}
export function DeviceBreakdown({
  c,
  snap,
  open,
}: { open: () => void } & Info) {
  const keys = [...(c.devices.hybrid ? ["cpu"] : []), ...ids(c)];
  return (
    <button className="breakdown" onClick={open} title="View hardware">
      {keys.map((id) => {
        const g = card(snap, id),
          w = snap.live.workers.find((x) => x.id === id);
        return (
          <span key={id}>
            <span className="pair">
              {label(snap, id)}
              <b>{rate(w?.rate)}</b>
            </span>
            <small>
              {id === "cpu"
                ? c.threads + " threads"
                : !g
                  ? "Unavailable"
                  : (g.temp ?? "—") +
                    " °C · " +
                    (w?.load
                      ? w.load + "% load"
                      : (c.devices.caps[id] ?? 100) + "% limit")}
              {w?.reason ? " · " + w.reason : ""}
            </small>
          </span>
        );
      })}
    </button>
  );
}
export function Monitors({ c, snap }: Info) {
  const keys = ids(c);
  return (
    <>
      {(c.cpu || c.devices.hybrid) && (
        <Panel title="CPU mining">
          <div className="rows">
            <div className="pair">
              Worker threads
              <b>
                {c.threads} / {snap.capacity}
              </b>
            </div>
            <div className="pair">
              CPU hashrate
              <b>{rate(snap.live.workers.find((w) => w.id === "cpu")?.rate)}</b>
            </div>
            <small>
              The node runs CPU workers after sync. Temperature protection
              applies only to GPUs.
            </small>
          </div>
        </Panel>
      )}
      {!c.cpu && (
        <div className="monitorGrid">
          {(keys.length ? keys : [snap.devices[0]?.uuid ?? ""]).map((id) => (
            <Hardware
              key={id}
              worker={snap.live.workers.find((w) => w.id === id)}
              limit={c.limit}
              gpu={card(snap, id)}
              error={
                snap.sensorError ||
                (!card(snap, id) ? "Selected GPU unavailable" : null)
              }
            />
          ))}
        </div>
      )}
    </>
  );
}
export function Engine({ c, snap, unix }: Info & { unix: boolean }) {
  const l = snap.live;
  return (
    <Panel cls="groupEngine" title="Mining engine">
      <div className="rows">
        <div className="pair">
          mfc-node{unix ? "" : ".exe"}
          <b>{l.node ? "PID " + l.node : "Stopped"}</b>
        </div>
        {(c.cpu || c.devices.hybrid) && (
          <div className="pair">
            CPU threads<b>{c.threads}</b>
          </div>
        )}
        <div className="engineGrid">
          {ids(c).map((id) => {
            const g = card(snap, id),
              w = l.workers.find((x) => x.id === id);
            return (
              <div className="engineDevice" key={id}>
                <div className="pair">
                  {id === METAL_ID
                    ? "MFCMetalMiner"
                    : label(snap, id) +
                      " · MFCCudaMiner" +
                      (unix ? "" : ".exe")}
                  <b>{w?.pid ? "PID " + w.pid : "Stopped"}</b>
                </div>
                {id !== METAL_ID && (
                  <div className="pair">
                    Driver / Compute capability
                    <b>{g ? g.driver + " / " + g.compute : "—"}</b>
                  </div>
                )}
                <div className="pair">
                  GPU hashrate<b>{rate(w?.rate)}</b>
                </div>
                {id !== METAL_ID && (
                  <div className="pair">
                    Efficiency
                    <b>
                      {w?.rate && g?.watts
                        ? (w.rate / 1e6 / g.watts).toFixed(2) + " MH/s/W"
                        : "—"}
                    </b>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      </div>
    </Panel>
  );
}
