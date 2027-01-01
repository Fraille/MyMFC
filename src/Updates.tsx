import { version, betaVersion } from "../package.json";
import { useState, useEffect } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Panel } from "./panels";
import { readUpdateOptions, updateOptionsKey } from "./updateOptions";

export function useUpdates(enabled: boolean, unix: boolean) {
  const [prefs, setPrefs] = useState(() => readUpdateOptions(version));
  const [result, setResult] = useState<string | null>();
  const [notes, setNotes] = useState("");
  const [progress, setProgress] = useState<[number, number | null]>();
  const [ready, setReady] = useState<[number, string]>();
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  function change(
    key: "automatic" | "preview" | "download" | "notify",
    on: boolean,
  ) {
    const next = { ...prefs, [key]: on };
    try {
      localStorage.setItem(updateOptionsKey, JSON.stringify(next));
      setPrefs(next);
      setError("");
      if (key === "preview") {
        setResult(undefined);
        setReady(undefined);
      }
    } catch {
      setError("Could not save preferences.");
    }
  }
  async function download(tag: string) {
    setBusy("Downloading and verifying…");
    setProgress([0, null]);
    const progress = new Channel<[number, number | null]>(setProgress);
    setError("");
    try {
      setReady(
        await invoke<[number, string]>("download_update", { tag, progress }),
      );
    } catch (e) {
      setError(
        typeof e === "string" && e.startsWith("Download interrupted")
          ? e
          : "Download or signature verification failed. No update installed.",
      );
    } finally {
      progress.onmessage = () => {};
      setProgress(undefined);
      setBusy("");
    }
  }
  async function check(settings = prefs, startup = false) {
    setBusy("Checking GitHub…");
    setError("");
    setResult(undefined);
    setReady(undefined);
    try {
      const update = await invoke<{ tag: string; notes: string } | null>(
        "check_updates",
        {
          preview: settings.preview,
          notify: startup && settings.notify,
        },
      );
      setNotes(update?.notes ?? "");
      setResult(update?.tag ?? null);
      if (update && settings.download) await download(update.tag);
    } catch {
      setError("Could not check GitHub. Try again later.");
    } finally {
      setBusy("");
    }
  }
  useEffect(() => {
    const initial = readUpdateOptions(version, undefined, true);
    if (enabled && initial.automatic) void check(initial, true);
  }, [enabled]);
  async function install() {
    if (!ready || !result || busy) return;
    setBusy(
      unix
        ? "Confirm installation and wait for rollback preparation…"
        : "Waiting for confirmation…",
    );
    setError("");
    try {
      await invoke("install_update", { tag: result });
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy("");
    }
  }
  return {
    prefs,
    change,
    result,
    notes,
    progress,
    ready,
    busy,
    error,
    check,
    download,
    install,
  };
}
export function Updates({
  state: s,
  open,
  active,
  platform,
}: {
  platform: "Windows" | "macOS" | "Linux";
  state: ReturnType<typeof useUpdates>;
  open: () => void;
  active: boolean;
}) {
  return (
    <Panel
      title="Updates"
      action={
        <button disabled={!!s.busy} onClick={() => s.check()}>
          Check now
        </button>
      }
    >
      <fieldset className="rows" disabled={!!s.busy}>
        <small>Installed · {version}{version === betaVersion && " (Beta)"}</small>
        <label className="pair">
          Update channel
          <select
            value={s.prefs.preview ? "Preview" : "Stable"}
            onChange={(e) => s.change("preview", e.target.value === "Preview")}
          >
            <option>Stable</option>
            <option>Preview</option>
          </select>
        </label>
        {(
          [
            ["automatic", "Check GitHub at startup"],
            ["download", "Automatically download updates"],
            ["notify", "Notify on startup when an update is available"],
          ] as const
        ).map(([k, label]) => (
          <label key={k} className="pair">
            {label}
            <input
              type="checkbox"
              disabled={k === "notify" && !s.prefs.automatic}
              checked={s.prefs[k]}
              onChange={(e) => s.change(k, e.target.checked)}
            />
          </label>
        ))}
        <small>
          Stable is the default channel. Preview also includes experimental builds and release candidates.
          Installation requires confirmation.
          {platform === "Windows"
            ? " Portable copies update manually."
            : platform === "macOS"
              ? " MyMFC must be in a writable Applications folder. It restarts automatically and attempts rollback if startup fails."
              : " MyMFC downloads a signed rollback package and restarts automatically. Ubuntu may request administrator approval for both installation and rollback."}
        </small>
        <div className="pair">
          <small role="status">
            {s.busy ||
              (s.result === undefined
                ? "Not checked this session"
                : s.result === null
                  ? "No newer release on this channel."
                  : "Available · " + s.result)}
          </small>
          <button className="link" onClick={open}>
            View releases
          </button>
        </div>
        {s.result && s.notes && (
          <details>
            <summary>Release notes · GitHub (unsigned)</summary>
            <p
              style={{
                whiteSpace: "pre-wrap",
                overflowWrap: "anywhere",
                maxHeight: "12rem",
                overflowY: "auto",
              }}
            >
              {s.notes}
            </p>
          </details>
        )}
        {s.progress && (
          <div className="pair">
            <progress
              aria-label="Installer download"
              max={s.progress[1] ?? 1}
              value={s.progress[1] ? s.progress[0] : undefined}
            />
            <small>
              {(s.progress[0] / 1048576).toFixed(1)} MiB
              {s.progress[1]
                ? " · " +
                  Math.floor((100 * s.progress[0]) / s.progress[1]) +
                  "%"
                : ""}
            </small>
          </div>
        )}
        {s.error && <small role="alert">{s.error}</small>}
        {s.result &&
          (!s.ready ? (
            <button onClick={() => s.download(s.result!)}>
              Download and verify
            </button>
          ) : (
            <>
              <small>
                Signature verified · {(s.ready[0] / 1048576).toFixed(1)} MiB
              </small>
              {!s.notes && s.ready[1] && (
                <details>
                  <summary>GitHub notes · unsigned</summary>
                  <p style={{ overflowWrap: "anywhere" }}>{s.ready[1]}</p>
                </details>
              )}
              {active && <small>Stop mining before installation.</small>}
              <button className="primary" disabled={active} onClick={s.install}>
                Install and restart
              </button>
            </>
          ))}
      </fieldset>
    </Panel>
  );
}
