import { walletDialog } from "./walletDialog";
import { useRef, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Panel } from "./panels";
import { FileLock2, FolderOpen } from "lucide-react";

type Props = {
  account: string;
  restoring: boolean;
  accounts: string[];
  close: () => void;
  done: (account: string) => void;
};
export function backupRecorded(address: string) {
  try {
    return localStorage.getItem("wallet-backup:" + address) === "1";
  } catch {
    return false;
  }
}
function recordBackup(address: string) {
  try {
    localStorage.setItem("wallet-backup:" + address, "1");
  } catch {
    /* A metadata error must not change a successful export. */
  }
}
function forget(token: string) {
  void invoke("forget_backup", { token }).catch(() => {});
}
export function Backup({ account, restoring, accounts, close, done }: Props) {
  const [token, setToken] = useState("");
  const [expected, setExpected] = useState("");
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const mounted = useRef(false);
  const locked = useRef(false);
  const leave = useRef(close);
  const first = useRef<HTMLInputElement>(null);
  const second = useRef<HTMLInputElement>(null);
  const repeat = useRef<HTMLInputElement>(null);
  const existing = !!expected && accounts.includes(expected);
  const minimum = restoring ? 8 : 12;
  const choosing = restoring && !token;
  const inspecting = restoring && !!token && !expected;
  useEffect(() => {
    leave.current = close;
  }, [close]);
  useEffect(() => {
    mounted.current = true;
    function dismiss() {
      if (!locked.current) leave.current();
    }
    window.addEventListener("blur", dismiss);
    return () => {
      mounted.current = false;
      window.removeEventListener("blur", dismiss);
    };
  }, []);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      if (!locked.current) leave.current();
    }, 300000);
    return () => {
      clearTimeout(timer);
      if (token) forget(token);
    };
  }, [token]);
  async function submit() {
    if (locked.current || saved || existing) return;
    setError("");
    locked.current = true;
    setBusy(true);
    try {
      if (choosing) {
        const id = await walletDialog<string | null>("choose_backup");
        if (id) {
          if (mounted.current) setToken(id);
          else forget(id);
        }
        return;
      }
      const password = first.current!.value;
      if (inspecting) {
        const addr = await invoke<string>("inspect_backup", {
          token,
          password,
        });
        if (!mounted.current) return;
        if (!document.hasFocus()) {
          close();
          return;
        }
        if (accounts.includes(addr)) first.current!.value = "";
        setExpected(addr);
        return;
      }
      const pass = second.current!.value;
      if (!pass.trim() || [...pass].length < minimum || [...pass].length > 256) {
        setError(`Use ${minimum} to 256 characters.`);
        return;
      }
      if (pass !== repeat.current!.value) {
        setError("Passwords do not match.");
        return;
      }
      if (pass === password) {
        setError("Use different passwords for the backup and this computer.");
        return;
      }
      first.current!.value = second.current!.value = repeat.current!.value = "";
      if (restoring) {
        await invoke("restore_backup", {
          token,
          password,
          expected,
          localPassword: pass,
        });
        recordBackup(expected);
        if (mounted.current) done(expected);
      } else {
        const ok = await walletDialog<boolean>("export_backup", {
          account,
          password,
          backupPassword: pass,
        });
        if (ok) recordBackup(account);
        if (mounted.current) setSaved(ok);
      }
    } catch (e) {
      if (first.current) first.current.value = "";
      if (restoring) {
        setToken("");
        setExpected("");
      }
      setError(
        typeof e === "string"
          ? e
          : "Could not complete this operation. Check the file and passwords.",
      );
    } finally {
      locked.current = false;
      if (mounted.current) setBusy(false);
    }
  }
  return (
    <Panel
      title={restoring ? "Restore from backup" : "Encrypted backup"}
      action={<small>Mainnet · One account</small>}
    >
      <form
        className="localAccount"
        autoComplete="off"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        {saved ? (
          <p role="status">
            Backup saved and verified. Store the .mymfc file and its password
            separately. Keep your recovery phrase offline.
          </p>
        ) : (
          <>
            {restoring ? (
              <small>
                Choose a .mymfc file created by MyMFC. Verify its address before
                importing. Existing accounts will not be replaced.
              </small>
            ) : (
              <>
                <div>
                  Selected account<code>{account}</code>
                </div>
                <small>
                  Back up the recovery key only. Activity, names and mining
                  settings are excluded. Choose a separate password and a new
                  file name. You need this password to restore the file.
                </small>
              </>
            )}
            {!choosing && (
              <label hidden={existing}>
                {restoring ? "Backup password" : "Local password"}
                <input
                  ref={first}
                  type="password"
                  autoComplete="off"
                  readOnly={!!expected}
                  required={!existing}
                  disabled={busy}
                />
              </label>
            )}
            {expected && (
              <div role="status">
                Verified Mainnet address<code>{expected}</code>
                <small>
                  {existing
                    ? "Already stored on this computer. No changes were made."
                    : "Compare the full address with your records. Restoring will look it up at mf.life. Mining payouts stay unchanged."}
                </small>
              </div>
            )}
            {!choosing && !inspecting && !existing && (
              <>
                <label>
                  {restoring ? "New local password" : "New backup password"}
                  <input
                    type="password"
                    ref={second}
                    required
                    autoComplete="off"
                    disabled={busy}
                  />
                </label>
                <label>
                  Repeat password
                  <input
                    type="password"
                    ref={repeat}
                    required
                    autoComplete="off"
                    disabled={busy}
                  />
                </label>
                <small>
                  Use {minimum} to 256 characters. Changing the local password does not
                  change any backup file.
                </small>
              </>
            )}
          </>
        )}
        {error && <p role="alert">{error}</p>}
        <div className="walletActions">
          {!saved && !existing && (
            <button disabled={busy} className="primary" type="submit">
              {busy ? (
                "Working…"
              ) : choosing ? (
                <>
                  <FolderOpen size={16} />
                  Choose file
                </>
              ) : inspecting ? (
                "Verify backup"
              ) : restoring ? (
                "Restore account"
              ) : (
                <>
                  <FileLock2 size={16} />
                  Save backup
                </>
              )}
            </button>
          )}
          <button type="button" onClick={close} disabled={busy}>
            {saved || existing ? "Done" : "Cancel"}
          </button>
        </div>
      </form>
    </Panel>
  );
}
