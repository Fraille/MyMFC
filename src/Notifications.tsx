import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Snapshot } from "./data";
import { Panel } from "./panels";

const groups = [
  [
    "Wallet",
    [
      ["incoming", "MFC received"],
      ["finalized", "Transfer finalized"],
      ["failed", "Transfer failed or expired"],
    ],
  ],
  [
    "Mining",
    [
      ["block", "Block found"],
      ["stop", "Emergency or safety stop and session errors"],
      ["disconnected", "Node connection lost"],
    ],
  ],
  ["MFCoin network", [["network", "Important Mainnet alerts"]]],
  ["Privacy", [["hideAmounts", "Hide amounts in notifications"]]],
] as const;
type Preferences = Record<(typeof groups)[number][1][number][0], boolean>;

export function Notifications({
  notices,
  openAlerts,
  privacy,
  linux,
  macos = false,
}: {
  notices: Snapshot["networkNotices"];
  openAlerts: () => void;
  privacy: boolean;
  linux: boolean;
  macos?: boolean;
}) {
  const [settings, setSettings] = useState<Preferences>();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    invoke<Preferences>("preferences")
      .then(setSettings)
      .catch(() =>
        setError("Could not load notifications. Reopen Settings to retry."),
      );
  }, []);
  async function apply(next?: Preferences) {
    setBusy(true);
    setMessage("");
    setError("");
    try {
      if (next) {
        await invoke("save_notifications", { settings: next });
        setSettings(next);
        setMessage("Saved");
      } else {
        const banners = await invoke<boolean | null>("test_notification");
        setMessage(
          macos
            ? banners === false
              ? "Test accepted by macOS. Banners are off. Check System Settings → Notifications → MyMFC and enable alerts."
              : "Test accepted by macOS. Check Notification Center. Focus or screen sharing may hide banners."
            : linux
              ? "Test accepted by the desktop notification service."
              : "Test sent to Windows. Check Notification Center.",
        );
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Panel
      title="Notifications"
      cls="notificationPanel"
      action={
        <button className="link" disabled={busy} onClick={() => apply()}>
          Send test
        </button>
      }
    >
      <small>
        {macos
          ? "Enable an alert or send a test to request permission. Focus and system settings may silence alerts. Keep MyMFC running to receive them."
          : linux
            ? "Desktop notifications work while MyMFC is open. Your desktop settings may silence them."
            : "Windows notifications work while MyMFC is open, including in the tray."}{" "}
        Changes save automatically.
      </small>
      {settings &&
        groups.map(([group, items]) => (
          <fieldset className="rows" key={group} disabled={busy}>
            <legend>{group}</legend>
            {items.map(([key, label]) => (
              <label className="pair" key={key}>
                {label}
                <input
                  type="checkbox"
                  checked={settings[key]}
                  onChange={(e) =>
                    apply({ ...settings, [key]: e.target.checked })
                  }
                />
              </label>
            ))}
            {group === "Wallet" && (
              <small>
                Incoming alerts check public addresses of local and watch-only
                accounts at mf.life every minute, even when Wallet is locked.
                The first check skips past activity.
              </small>
            )}
            {group === "MFCoin network" && (
              <>
                <small>
                  Checks the official mf.life Atom feed every 15 minutes while
                  MyMFC is running. No wallet addresses are sent.
                </small>
                {settings.network && (
                  <>
                    {notices?.failed && (
                      <small className="bad">
                        Feed unavailable. Previous notices may be outdated.
                      </small>
                    )}
                    {notices?.checked ? (
                      <>
                        <small>
                          Last successful check ·{" "}
                          {new Date(notices.checked * 1000).toLocaleString()}
                        </small>
                        {notices.latest.length === 0 && (
                          <small>No recent Mainnet notices.</small>
                        )}
                        {notices.latest.map((title, i) => (
                          <small key={i} style={{ overflowWrap: "anywhere" }}>
                            {title}
                          </small>
                        ))}
                        {notices.delivery_failed && (
                          <small className="bad">
                            Could not send a desktop alert. Check notification
                            permissions.
                          </small>
                        )}
                      </>
                    ) : (
                      !notices?.failed && <small>Checking for notices…</small>
                    )}
                  </>
                )}
                <button className="link" onClick={openAlerts}>
                  View official alerts
                </button>
              </>
            )}
            {group === "Privacy" && (
              <small>
                {privacy
                  ? "Privacy mode is on. New alerts always hide amounts."
                  : macos
                    ? "macOS may show alerts on the lock screen and keep them in Notification Center."
                    : linux
                      ? "Your desktop may show alerts on the lock screen and keep them in notification history."
                      : "Windows may show notifications on the lock screen and keep them in Notification Center."}
              </small>
            )}
          </fieldset>
        ))}
      {error ? (
        <p role="alert" className="bad">
          {error}
        </p>
      ) : (
        <small role="status">{busy ? "Working…" : message}</small>
      )}
    </Panel>
  );
}
