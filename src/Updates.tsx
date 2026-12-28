import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Panel } from "./panels";

const preference = "check-github-at-start";
function enabled() {
  try {
    return localStorage.getItem(preference) === "1";
  } catch {
    return false;
  }
}
export function useUpdates() {
  const [automatic, setAutomatic] = useState(enabled);
  const [result, setResult] = useState<string | null>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function check() {
    setBusy(true);
    setError("");
    setResult(undefined);
    try {
      setResult(await invoke<string | null>("check_updates"));
    } catch {
      setError("Could not check GitHub. Try again later.");
    } finally {
      setBusy(false);
    }
  }
  useEffect(() => {
    if (enabled()) void check();
  }, []);
  function change(on: boolean) {
    try {
      localStorage.setItem(preference, on ? "1" : "0");
      setAutomatic(on);
    } catch {
      setError("Could not save this preference.");
    }
  }
  return { automatic, change, result, busy, error, check };
}

export function Updates({
  state,
  open,
}: {
  state: ReturnType<typeof useUpdates>;
  open: () => void;
}) {
  return (
    <Panel
      title="Updates"
      action={
        <button disabled={state.busy} onClick={state.check}>
          Check now
        </button>
      }
    >
      <div className="rows">
        <label className="pair">
          Check GitHub at startup
          <input
            type="checkbox"
            checked={state.automatic}
            onChange={(e) => state.change(e.target.checked)}
          />
        </label>
        <small>
          Includes Windows pre-releases. Checks version information only. No
          automatic downloads or installation.
        </small>
        <div className="pair">
          <small role="status">
            {state.error ||
              (state.busy
                ? "Checking GitHub…"
                : state.result === undefined
                  ? "Not checked this session"
                  : state.result === null
                    ? "You’re up to date."
                    : "Available · " + state.result)}
          </small>
          <button className="link" onClick={open}>
            View releases
          </button>
        </div>
      </div>
    </Panel>
  );
}
