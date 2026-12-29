import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Panel } from "./panels";
const defaults = {
  automatic: false,
  preview: true,
  download: false,
  notify: false,
};
function read() {
  try {
    const raw = JSON.parse(localStorage.getItem("update-options") || "null");
    return raw
      ? {
          automatic: raw.automatic === true,
          preview: raw.preview === true,
          download: raw.download === true,
          notify: raw.notify === true,
        }
      : {
          ...defaults,
          automatic: localStorage.getItem("check-github-at-start") === "1",
        };
  } catch {
    return defaults;
  }
}
export function useUpdates(enabled: boolean) {
  const [prefs, setPrefs] = useState(read);
  const [result, setResult] = useState<string | null>();
  const [ready, setReady] = useState<[number, string]>();
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");
  function change(key: keyof typeof defaults, on: boolean) {
    const next = { ...prefs, [key]: on };
    try {
      localStorage.setItem("update-options", JSON.stringify(next));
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
    setError("");
    try {
      setReady(await invoke<[number, string]>("download_update", { tag }));
    } catch {
      setError(
        "Download or signature verification failed. No update installed.",
      );
    } finally {
      setBusy("");
    }
  }
  async function check(settings = prefs, startup = false) {
    setBusy("Checking GitHub…");
    setError("");
    setResult(undefined);
    setReady(undefined);
    try {
      const tag = await invoke<string | null>("check_updates", {
        preview: settings.preview,
        notify: startup && settings.notify,
      });
      setResult(tag);
      if (tag && settings.download) await download(tag);
    } catch {
      setError("Could not check GitHub. Try again later.");
    } finally {
      setBusy("");
    }
  }
  useEffect(() => {
    const initial = read();
    if (enabled && initial.automatic) void check(initial, true);
  }, [enabled]);
  async function install() {
    if (!ready || !result || busy) return;
    setBusy("Waiting for confirmation…");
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
        <small>Installed · {platform === "Windows" ? "0.8.0-dev.3" : "0.9.1-dev.4"}</small>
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
          Preview includes pre-releases. Installation requires confirmation.
          {platform === "Windows"
            ? "Portable copies update manually."
            : platform === "macOS"
              ? "Only signed Apple Silicon updates are listed. After confirmation MyMFC quits. Drag MyMFC from the disk image to Applications, then reopen it."
              : "Only signed Ubuntu amd64 updates are listed. After confirmation MyMFC quits. Finish installation in the system package manager, then reopen MyMFC."}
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
              {s.ready[1] && (
                <details>
                  <summary>GitHub notes · unsigned</summary>
                  <p style={{ overflowWrap: "anywhere" }}>{s.ready[1]}</p>
                </details>
              )}
              {active && <small>Stop mining before installation.</small>}
              <button className="primary" disabled={active} onClick={s.install}>
                {platform === "Windows"
                  ? "Install and restart"
                  : platform === "macOS"
                    ? "Open disk image and quit"
                    : "Open installer and quit"}
              </button>
            </>
          ))}
      </fieldset>
    </Panel>
  );
}
