import { useState } from "react";
import { Panel } from "./panels";

const maxMinutes = 1440;

function valid(minutes: number) {
  return Number.isInteger(minutes) && minutes >= 1 && minutes <= maxMinutes;
}

function read() {
  try {
    const minutes = Number(localStorage.getItem("wallet-idle-minutes"));
    const flag = (name: string) => (localStorage.getItem(name) ?? "0") !== "0";
    return {
      startup: flag("wallet-lock-on-startup"),
      minimize: flag("wallet-lock-on-minimize"),
      idle: flag("wallet-lock-on-idle"),
      minutes: valid(minutes) ? minutes : 5,
    };
  } catch {
    return { startup: true, minimize: true, idle: true, minutes: 5 };
  }
}

const keys = {
  startup: "wallet-lock-on-startup",
  minimize: "wallet-lock-on-minimize",
  idle: "wallet-lock-on-idle",
  minutes: "wallet-idle-minutes",
};

export function useWalletSecurity(report: (message: string) => void) {
  const [prefs, setPrefs] = useState(read);
  function save<K extends keyof typeof prefs>(key: K, value: typeof prefs[K]) {
    try {
      localStorage.setItem(keys[key], String(Number(value)));
      setPrefs((prev) => ({ ...prev, [key]: value }));
    } catch {
      report("Could not save wallet lock preference.");
    }
  }
  return { prefs, save };
}

export function WalletSecurity({
  prefs, save, coversOnBlur,
}: ReturnType<typeof useWalletSecurity> & { coversOnBlur: boolean }) {
  const [draft, setDraft] = useState(String(prefs.minutes));
  const toggle = (key: "startup" | "idle" | "minimize", title: string) => (
    <label className="pair">
      {title}
      <input
        type="checkbox"
        checked={prefs[key]}
        onChange={(event) => save(key, event.currentTarget.checked)}
      />
    </label>
  );
  return (
    <Panel title="Wallet security">
      <div className="rows">
        {toggle("startup", "Require wallet password on startup")}
        <small>
          When off, anyone who restarts MyMFC can view the first local account.
          Sending still requires your password.
        </small>
        {toggle("idle", "Lock wallet after inactivity")}
        {prefs.idle && (
          <>
            <label className="pair">
              Inactivity (minutes)
              <input
                type="number"
                min={1}
                max={maxMinutes}
                step={1}
                required
                style={{ width: "7rem" }}
                value={draft}
                onChange={(event) => {
                  const { value, valueAsNumber } = event.currentTarget;
                  setDraft(value);
                  if (valid(valueAsNumber)) save("minutes", valueAsNumber);
                }}
                onBlur={() => setDraft(String(prefs.minutes))}
              />
            </label>
            {!valid(Number(draft)) && (
              <small role="alert">Enter a whole number from 1 to 1440. The last valid value still applies.</small>
            )}
          </>
        )}
        {toggle("minimize", "Lock wallet on minimize")}
        <small>
          Includes hiding to the tray{coversOnBlur && " and switching apps"}.
          Leaving Wallet, changing accounts or enabling privacy mode always locks the view.
        </small>
      </div>
    </Panel>
  );
}
