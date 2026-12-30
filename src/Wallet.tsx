import { useState, useEffect, useLayoutEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { createPortal } from "react-dom";
import { LockKeyhole, Copy, Plus, ArrowDownLeft, Check } from "lucide-react";
import { Panel, Empty, Segments } from "./panels";
import { usePoll, coins, short } from "./data";
import "./wallet.css";
import { walletDialogOpen } from "./walletDialog";
import { Backup, backupRecorded } from "./Backup";
import { Contacts, type Contact } from "./Contacts";
import { Send } from "./Send";
import { LocalAccount, type Action } from "./LocalAccount";

type Activity = {
  address: string;
  total: string;
  reserved: string;
  available: string;
  events: {
    block: number;
    counterparty?: string;
    kind: string;
    direction: "In" | "Out" | "Self";
    amount: string;
    status: string;
    time: string;
  }[];
};
type Props = {
  showMining: boolean;
  openOnStart: boolean;
  setFirstWallet: (first: boolean) => void;
  idleMinutes: number;
  epoch: number;
  lockOnMinimize: boolean;
  linux: boolean;
  macos: boolean;
  contactsPage: boolean;
  manage: boolean;
  side: HTMLDivElement | null;
  navigate: (manage: boolean) => void;
  payout: string;
  active: boolean;
  privacy: boolean;
  setPayout: (address: string) => Promise<void>;
};
function Receive({ address }: { address: string }) {
  const [matrix, setMatrix] = useState<string[]>();
  const [error, setError] = useState(false);
  useEffect(() => {
    let current = true;
    invoke<string[]>("receive_qr", { address })
      .then((rows) => {
        if (current) setMatrix(rows);
      })
      .catch(() => {
        if (current) setError(true);
      });
    return () => {
      current = false;
    };
  }, [address]);
  if (!matrix)
    return <small>{error ? "QR unavailable" : "Preparing QR…"}</small>;
  const size = matrix.length + 8;
  return (
    <svg
      className="receiveQR"
      role="img"
      aria-label="Mainnet receive QR"
      viewBox={["0", "0", size, size].join(" ")}
      shapeRendering="crispEdges"
    >
      <rect width={size} height={size} fill="white" />
      <path
        fill="black"
        d={matrix
          .map((row, y) =>
            Array.from(row, (cell, x) =>
              cell === "1" ? "M" + (x + 4) + " " + (y + 4) + "h1v1h-1z" : "",
            ).join(""),
          )
          .join("")}
      />
    </svg>
  );
}

function Details({
  showMining,
  local,
  address,
  active,
  payout,
  setPayout,
  remove,
  manage,
  side,
  name,
  rename,
  accountActions,
  contacts,
  prefill,
}: {
  contacts: Contact[];
  prefill: string;
  name: string;
  rename: (name: string) => boolean;
  accountActions: React.ReactNode;
  local: boolean;
  address: string;
  remove: () => Promise<void>;
} & Omit<Props, "privacy" | "navigate">) {
  const [receiving, setReceiving] = useState(false);
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(name);
  const receive = (
    <button aria-expanded={receiving} onClick={() => setReceiving(!receiving)}>
      <ArrowDownLeft size={16} />
      Receive
    </button>
  );
  const [hidden, setHidden] = useState(false);
  const balance = (value?: string) => (hidden ? "••••" : coins(value));
  const [confirmation, setConfirmation] = useState<"payout" | "remove" | null>(
    null,
  );
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const request = usePoll<Activity>("wallet_activity", 60, address);
  const value = request?.value?.address === address ? request.value : undefined;
  const [direction, setDirection] = useState("All");
  const [status, setStatus] = useState("");
  const events = value?.events ?? [];
  const statuses = [
    ...new Set(
      events
        .map((e) => e.status.toLowerCase())
        .concat(status)
        .filter(Boolean),
    ),
  ].sort();
  const visibleEvents = events.filter(
    (e) =>
      (direction === "All" ||
        direction ===
          (e.direction === "In"
            ? "Incoming"
            : e.direction === "Out"
              ? "Outgoing"
              : "Self")) &&
      (!status || e.status.toLowerCase() === status),
  );
  const current = payout === address;
  async function copy() {
    try {
      await navigator.clipboard.writeText(address);
      setMessage("Address copied");
    } catch {
      setMessage("Clipboard unavailable. Select the address to copy it.");
    }
  }
  async function confirm() {
    setBusy(true);
    try {
      if (confirmation === "payout" && !active) await setPayout(address);
      else if (confirmation === "remove") await remove();
    } finally {
      setBusy(false);
      setConfirmation(null);
    }
  }
  return (
    <>
      {request?.error && value && (
        <small role="status">
          Cached balances · Last updated{" "}
          {new Date(request.time).toLocaleString()}
        </small>
      )}
      {side &&
        createPortal(
          <>
            <small>{local ? "Local · Key encrypted" : "Watch only"}</small>
            <section>
              <small>Public address</small>
              <code>{address}</code>
              <button className="link" onClick={copy}>
                <Copy size={14} />
                Copy address
              </button>
              <small role="status">{message}</small>
              <div className="pair">
                Network <b>Mainnet</b>
              </div>
              <div className="pair">
                Total balance <b>{balance(value?.total)} MFC</b>
              </div>
              <div className="pair">
                Reserved <b>{balance(value?.reserved)} MFC</b>
              </div>
              {request?.error && (
                <small>
                  {value ? "Cached balances" : "Account unavailable"}
                </small>
              )}
            </section>
            {showMining && <section>
              <small>
                {current
                  ? "Current mining payout address"
                  : "Not used for mining"}
              </small>
            </section>}
          </>,
          side,
        )}
      {manage ? (
        <>
          <Panel
            title="Selected wallet"
            action={
              <small>{local ? "Local · Key encrypted" : "Watch only"}</small>
            }
          >
            <div className="walletInfo">
              <code>{address}</code>
            </div>
            <div className="walletSetting">
              <div>
                Wallet name<small>{name || short(address)}</small>
              </div>
              {!editing && (
                <button onClick={() => setEditing(true)}>Rename</button>
              )}
            </div>
            {editing && (
              <form
                className="walletForm"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (rename(draft.trim())) setEditing(false);
                }}
              >
                <input
                  autoFocus
                  aria-label="Wallet name"
                  maxLength={32}
                  placeholder="Local name"
                  value={draft}
                  onChange={(e) => setDraft(e.target.value)}
                />
                <button className="primary">Save name</button>
                <button
                  type="button"
                  onClick={() => {
                    setDraft(name);
                    setEditing(false);
                  }}
                >
                  Cancel
                </button>
              </form>
            )}

            <div className="walletSetting">
              {showMining && <div>
                Mining payout{" "}
                <small>
                  {current ? "Current payout address" : "Not used for mining"}
                </small>
              </div>}
              <div className="walletActions">
                {showMining && !current && (
                  <>
                    <button
                      disabled={active || busy}
                      onClick={() => setConfirmation("payout")}
                    >
                      Use for mining
                    </button>
                  </>
                )}
                {!local && (
                  <button
                    className="link"
                    disabled={busy}
                    onClick={() => setConfirmation("remove")}
                  >
                    Remove
                  </button>
                )}
              </div>
              {message && <small role="status">{message}</small>}
              {showMining && active && !current && (
                <small>Stop mining before changing the payout address.</small>
              )}
            </div>
            {confirmation && (
              <div className="walletConfirm">
                <span>
                  {confirmation === "remove"
                    ? "Remove this public address from the watch list?"
                    : "Use the address above for future mining payouts? This replaces the saved payout address."}
                </span>
                <div className="walletActions">
                  <button disabled={busy} onClick={() => setConfirmation(null)}>
                    Cancel
                  </button>
                  <button
                    className="primary"
                    disabled={busy || (active && confirmation === "payout")}
                    onClick={confirm}
                  >
                    {confirmation === "remove"
                      ? "Remove address"
                      : "Confirm payout"}
                  </button>
                </div>
              </div>
            )}

            {local && (
              <div className="walletSetting">
                <div>
                  Security<small>Encrypted on this computer</small>
                </div>
                <div className="walletActions">{accountActions}</div>
              </div>
            )}
          </Panel>
        </>
      ) : (
        <>
          <section className="walletBalance">
            <small>
              {local ? "Available to send" : "Spendable balance · Watch only"}
            </small>
            <button className="link" onClick={() => setHidden(!hidden)}>
              {hidden ? "Show balance" : "Hide balance"}
            </button>
            <div>
              <strong>{balance(value?.available)}</strong> MFC
            </div>
            <div className="walletFallback">
              <small>
                Total {balance(value?.total)} MFC · Reserved{" "}
                {balance(value?.reserved)} MFC
              </small>
            </div>
            {local ? (
              <Send
                contacts={contacts}
                prefill={prefill}
                address={address}
                receive={receiving ? null : receive}
              />
            ) : (
              !receiving && <div className="walletActions">{receive}</div>
            )}
            {receiving && (
              <div className="walletReceive">
                <Receive address={address} />
                <div className="walletInfo">
                  <small>
                    Receive native MFC on Mainnet only. Verify the full address.
                  </small>
                  <code>{address}</code>
                  <div className="walletActions">
                    <button onClick={copy}>
                      {message === "Address copied" ? (
                        <Check size={15} />
                      ) : (
                        <Copy size={15} />
                      )}
                      Copy address
                    </button>
                    <button onClick={() => setReceiving(false)}>Close</button>
                  </div>
                  <small>{message}</small>
                </div>
              </div>
            )}
          </section>
          <Panel
            title="Recent activity"
            action={
              <small>
                {request?.error
                  ? value
                    ? "Cached · update failed"
                    : "Account unavailable"
                  : value
                    ? "Updated " + new Date(request!.time).toLocaleTimeString()
                    : "Updating…"}
              </small>
            }
          >
            {events.length > 0 && (
              <div
                className="activityFilters"
                role="group"
                aria-label="Activity filters"
              >
                <Segments
                  options={["All", "Incoming", "Outgoing", "Self"]}
                  current={direction}
                  onChange={setDirection}
                />
                <select
                  aria-label="Activity status"
                  value={status}
                  onChange={(e) => setStatus(e.target.value)}
                >
                  <option value="">All statuses</option>
                  {statuses.map((s) => (
                    <option key={s} value={s}>
                      {s[0].toUpperCase() + s.slice(1)}
                    </option>
                  ))}
                </select>
                <small aria-live="polite">
                  {visibleEvents.length} of {events.length}
                </small>
              </div>
            )}
            {!value ? (
              <Empty>
                {request?.error
                  ? "Could not verify Mainnet data. Retrying…"
                  : "Loading account…"}
              </Empty>
            ) : !value.events.length ? (
              <Empty>No recent native MFC activity.</Empty>
            ) : !visibleEvents.length ? (
              <Empty>
                No matching activity.{" "}
                <button
                  onClick={() => {
                    setDirection("All");
                    setStatus("");
                  }}
                >
                  Clear filters
                </button>
              </Empty>
            ) : (
              <ul className="walletActivity">
                {visibleEvents.map((e, i) => (
                  <li key={i}>
                    <div>
                      <span>
                        {e.kind === "transfer"
                          ? e.direction === "In"
                            ? "Received"
                            : e.direction === "Out"
                              ? "Sent"
                              : "Self transfer"
                          : e.direction + " · " + e.kind}
                      </span>
                      {e.counterparty &&
                        contacts.some((c) => c.address === e.counterparty) && (
                          <small title={e.counterparty}>
                            {
                              contacts.find((c) => c.address === e.counterparty)
                                ?.name
                            }{" "}
                            · {short(e.counterparty)}
                          </small>
                        )}
                      <small>
                        {new Date(e.time).toLocaleString("en-GB", {
                          day: "2-digit",
                          month: "short",
                          hour: "2-digit",
                          minute: "2-digit",
                        })}{" "}
                        · #{e.block.toLocaleString("en-US")}
                      </small>
                    </div>
                    <div>
                      <span>
                        {e.direction === "In"
                          ? "+"
                          : e.direction === "Out"
                            ? "−"
                            : ""}
                        {coins(e.amount)}
                      </span>{" "}
                      MFC
                      <small>{e.status}</small>
                    </div>
                  </li>
                ))}
              </ul>
            )}
            <small>
              Native MFC events from the latest 30 Explorer entries. Deposits
              may include mining rewards.
            </small>
          </Panel>
        </>
      )}
    </>
  );
}
export function Wallet(props: Props) {
  const [protection, setProtection] = useState<"pending" | "ready" | "failed">(
    "pending",
  );
  const [retry, setRetry] = useState(0);
  // null permits the first account listing once. Never retain a password.
  const [verified, setVerified] = useState<string | null>(props.openOnStart ? null : "");
  const { setFirstWallet } = props;
  useEffect(() => setFirstWallet(false), [setFirstWallet]);
  const [cycle, setCycle] = useState(0);
  const [selected, setSelected] = useState("");
  useEffect(() => {
    let live = true;
    if (props.linux || props.macos) return;
    invoke("protect_wallet_screen", { enabled: true })
      .then(() => {
        if (live) setProtection("ready");
      })
      .catch(() => {
        if (live) setProtection("failed");
      });
    return () => {
      live = false;
      void invoke("protect_wallet_screen", { enabled: false }).catch(() => {});
    };
  }, [retry, props.linux, props.macos]);
  useLayoutEffect(() => {
    if ((!props.linux && !props.macos) || props.privacy) return;
    const root = document.documentElement;
    let deferred = false;
    function resetView() {
      if (props.lockOnMinimize) setVerified("");
      setCycle((c) => c + 1);
    }
    function cover() {
      root.classList.add("walletCovered");
      deferred = walletDialogOpen();
      if (!deferred) resetView();
    }
    function reveal() {
      if (document.hidden) return;
      deferred = false;
      root.classList.remove("walletCovered");
    }
    function visibility() {
      if (document.hidden) cover();
      else if (document.hasFocus()) reveal();
    }
    if (!document.hasFocus() || document.hidden) cover();
    window.addEventListener("blur", cover);
    window.addEventListener("focus", reveal);
    document.addEventListener("visibilitychange", visibility);
    const timer = window.setInterval(() => {
      if (deferred && !walletDialogOpen()) {
        deferred = false;
        if (!document.hasFocus()) resetView();
      }
    }, 500);
    return () => {
      clearInterval(timer);
      root.classList.remove("walletCovered");
      window.removeEventListener("blur", cover);
      window.removeEventListener("focus", reveal);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [props.linux, props.macos, props.privacy, props.lockOnMinimize]);
  useEffect(() => {
    if (props.privacy) return;
    const idleLimit = props.idleMinutes * 60_000;
    let last = Date.now();
    const lock = () => {
      last = Date.now();
      setVerified("");
      setCycle((c) => c + 1);
    };
    const expired = () =>
      idleLimit > 0 && (Date.now() - last >= idleLimit || Date.now() < last);
    const activity = (e: Event) => {
      // Never swallow navigation or mining controls, especially Emergency stop.
      if (
        !e.isTrusted ||
        !(e.target instanceof Element) ||
        !e.target.closest("main section, .walletAside")
      )
        return;
      if (expired()) {
        e.preventDefault();
        e.stopPropagation();
        lock();
      } else last = Date.now();
    };
    const check = () => {
      if (expired() || (document.hidden && props.lockOnMinimize)) lock();
      else if (document.hidden) setCycle((c) => c + 1);
    };
    const events = idleLimit === 0 ? [] : ["pointerdown", "keydown", "wheel", "click"];
    for (const name of events)
      window.addEventListener(name, activity, {
        capture: true,
        passive: false,
      });
    document.addEventListener("visibilitychange", check);
    window.addEventListener("focus", check);
    const timer = idleLimit === 0 ? undefined : window.setInterval(() => {
      if (expired()) lock();
    }, 1000);
    return () => {
      clearInterval(timer);
      for (const name of events)
        window.removeEventListener(name, activity, true);
      document.removeEventListener("visibilitychange", check);
      window.removeEventListener("focus", check);
    };
  }, [props.privacy, props.lockOnMinimize, props.idleMinutes]);
  if (props.privacy)
    return (
      <Empty>Disable privacy mode to view wallet addresses and balances.</Empty>
    );
  if (!props.linux && !props.macos && protection === "pending")
    return <Empty>Preparing wallet…</Empty>;
  if (!props.linux && !props.macos && protection === "failed")
    return (
      <section>
        <p role="alert">
          Windows capture protection unavailable. Wallet is hidden.
        </p>
        <button
          onClick={() => {
            setProtection("pending");
            setRetry((x) => x + 1);
          }}
        >
          Retry
        </button>
      </section>
    );
  return (
    <>
      {(props.linux || props.macos) && props.manage && (
        <small role="note">
          {props.macos ? "macOS" : "Linux"} · Wallet details are hidden when you switch apps.
          Screen capture remains possible. Stop sharing before viewing secrets.
        </small>
      )}
      <WalletView
        key={`${props.epoch}:${cycle}`}
        verified={verified}
        setVerified={setVerified}
        {...props}
        selected={selected}
        setSelected={setSelected}
        lock={() => {
          setVerified("");
          setCycle((c) => c + 1);
        }}
      />
    </>
  );
}

function Unlock({ address, unlock }: { address: string; unlock: () => void }) {
  const password = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const live = useRef(false);
  useEffect(() => {
    live.current = true;
    function clear() {
      if (password.current) password.current.value = "";
    }
    window.addEventListener("blur", clear);
    return () => {
      live.current = false;
      window.removeEventListener("blur", clear);
    };
  }, []);
  async function submit() {
    if (busy || !password.current?.value) return;
    const pass = password.current.value;
    password.current.value = "";
    setBusy(true);
    setError(false);
    try {
      await invoke("check_local_account", { address, password: pass });
      if (live.current && document.hasFocus() && !document.hidden) unlock();
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  }
  return (
    <Panel title="Wallet locked" action={<LockKeyhole size={16} />}>
      <form
        className="localAccount"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <label>
          Local password
          <input
            required
            disabled={busy}
            type="password"
            ref={password}
            autoComplete="off"
          />
        </label>
        <small>
          You can change automatic locking in Settings → Wallet security.
          Sending still requires your password.
        </small>
        {error && (
          <div role="alert">
            Could not verify this wallet. Check the selected account and
            password.
          </div>
        )}
        <div className="walletActions">
          <button className="primary" disabled={busy}>
            {busy ? "Checking…" : "Unlock view"}
          </button>
        </div>
      </form>
    </Panel>
  );
}
function WalletView({
  verified,
  setVerified,
  selected,
  setSelected,
  lock,
  ...props
}: Props & {
  verified: string | null;
  setVerified: React.Dispatch<React.SetStateAction<string | null>>;
  selected: string;
  setSelected: (a: string) => void;
  lock: () => void;
}) {
  const [contacts, setContacts] = useState<Contact[]>([]);
  const [prefill, setPrefill] = useState("");
  useEffect(() => {
    if (!props.contactsPage) setPrefill("");
  }, [props.contactsPage]);
  const [loaded, setLoaded] = useState(false);
  const [unavailable, setUnavailable] = useState(false);
  const [names, setNames] = useState<Record<string, string>>(() => {
    try {
      const raw = JSON.parse(localStorage.getItem("walletNames") || "{}");
      return Object.fromEntries(
        Object.entries(raw).filter(([, v]) => typeof v === "string"),
      ) as Record<string, string>;
    } catch {
      return {};
    }
  });
  const [local, setLocal] = useState<string[]>([]);
  const [action, setAction] = useState<Action | "Backup" | "Import">();
  const [watchLoaded, setWatchLoaded] = useState(false);
  const [stored, setStored] = useState<string[]>([]);

  const [draft, setDraft] = useState("");
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const all = [...new Set([...local, ...stored].filter(Boolean))];
  const address = all.includes(selected) ? selected : all[0];
  const owned = local.includes(address);
  const locked = owned && verified !== address;
  function rename(name: string) {
    if (/[\u202a-\u202e\u2066-\u2069]/u.test(name)) {
      setError("Use a plain wallet name.");
      return false;
    }
    const next = { ...names, [address]: name };
    try {
      localStorage.setItem("walletNames", JSON.stringify(next));
      setNames(next);
      setError("");
      return true;
    } catch {
      setError("Could not save the local name.");
      return false;
    }
  }
  useEffect(() => {
    if (props.privacy || !props.manage) setAction(undefined);
  }, [props.privacy, props.manage]);
  useEffect(() => {
    let current = true;
    invoke<Contact[]>("wallet_contacts", {
      action: "list",
      name: "",
      address: "",
    })
      .then((rows) => {
        if (current) setContacts(rows);
      })
      .catch(() => {
        if (current) setError("Contacts unavailable.");
      });
    invoke<string[]>("local_accounts")
      .then((a) => {
        if (current) {
          setVerified((current) => current ?? a[0] ?? "");
          setLocal(a);
          setLoaded(true);
        }
      })
      .catch(() => {
        if (current) setUnavailable(true);
      });
    invoke<string[]>("watch_accounts", { action: "list", address: "" })
      .then((a) => {
        if (current) {
          setStored(a);
          setWatchLoaded(true);
        }
      })
      .catch(() => {
        if (current) {
          setWatchLoaded(true);
          setError("Watch list unavailable.");
        }
      });
    return () => {
      current = false;
    };
  }, [props.linux, setVerified]);
  async function update(action: "add" | "remove", target: string) {
    setBusy(true);
    setError("");
    try {
      const next = await invoke<string[]>("watch_accounts", {
        action,
        address: target,
      });
      setStored(next);
      setSelected(action === "add" ? target : "");
      setDraft("");
      setAdding(false);
    } catch {
      setError(
        action === "add"
          ? "Could not add address. Check the Mainnet address and checksum."
          : "Could not remove address.",
      );
    } finally {
      setBusy(false);
    }
  }
  if (unavailable)
    return (
      <section>
        <p role="alert">Local accounts unavailable.</p>
        <button onClick={lock}>Retry</button>
      </section>
    );
  if (!loaded || !watchLoaded) return <Empty>Loading accounts…</Empty>;
  if (action && props.manage) {
    const handlers = {
      close: () => setAction(undefined),
      done: (a: string) => {
        setLocal((prev) => [...new Set([...prev, a])]);
        setSelected(a);
        setVerified(a);
        props.navigate(false);
        setAction(undefined);
        setAdding(false);
        setDraft("");
        setError("");
      },
    };
    return action === "Backup" || action === "Import" ? (
      <Backup
        account={address ?? ""}
        accounts={local}
        restoring={action === "Import"}
        {...handlers}
      />
    ) : (
      <LocalAccount action={action} address={address ?? ""} {...handlers} />
    );
  }
  return (
    <>
      <section className="walletBar">
        <div className="walletActions">
          <small>
            Mainnet ·{" "}
            {owned
              ? locked
                ? "Local · Locked"
                : "Local · Key encrypted"
              : address
                ? "Watch only"
                : "No account"}
          </small>
          {owned && !locked && (
            <button className="link" onClick={lock}>
              <LockKeyhole size={14} />
              Lock now
            </button>
          )}
        </div>
        {address && (
          <select
            aria-label="Wallet address"
            value={address}
            disabled={busy}
            onChange={(e) => {
              setVerified("");
              setSelected(e.target.value);
              setError("");
            }}
          >
            {all.map((a) => (
              <option key={a} value={a}>
                {names[a]
                  ? names[a] + " · "
                  : props.showMining && a === props.payout
                    ? "Payout · "
                    : local.includes(a)
                      ? "Local · "
                      : ""}
                {short(a)}
              </option>
            ))}
          </select>
        )}
      </section>
      {!address && !props.manage && !props.contactsPage && !error && (
        <Panel title="No wallets yet">
          <p>Create a wallet, restore one or watch a public Mainnet address.</p>
          <div className="walletActions walletAdd">
            <button
              className="primary"
              onClick={() => {
                setAction("Create");
                props.navigate(true);
              }}
            >
              Create wallet
            </button>
            <button
              onClick={() => {
                setAction("Restore");
                props.navigate(true);
              }}
            >
              Import from phrase
            </button>
            <button
              onClick={() => {
                setAction("Import");
                props.navigate(true);
              }}
            >
              Restore from backup
            </button>
            <button onClick={() => props.navigate(true)}>Watch address</button>
          </div>
        </Panel>
      )}
      {error && <div role="alert">{error}</div>}
      {locked && (
        <Unlock
          key={address}
          address={address}
          unlock={() => setVerified(address)}
        />
      )}
      {props.contactsPage &&
        !locked &&
        props.side &&
        createPortal(
          <>
            <small>
              {owned
                ? "Sending account"
                : address
                  ? "Watch only"
                  : "No account"}
            </small>
            {address && (
              <section>
                <small>{names[address] || "Public address"}</small>
                <code>{address}</code>
              </section>
            )}
            <section>
              <div className="pair">
                Network<b>Mainnet</b>
              </div>
              <div className="pair">
                Contacts<b>{contacts.length}</b>
              </div>
            </section>
          </>,
          props.side,
        )}
      {props.contactsPage && !locked && (
        <Contacts
          contacts={contacts}
          update={setContacts}
          sender={owned ? address : ""}
          send={(to) => {
            setPrefill(to);
            props.navigate(false);
          }}
        />
      )}
      {owned && !locked && !props.contactsPage && !backupRecorded(address) && (
        <section className="walletBar">
          <small>No backup recorded on this device.</small>
          <button
            className="link"
            onClick={() => {
              setAction("Backup");
              props.navigate(true);
            }}
          >
            Create backup
          </button>
        </section>
      )}
      {address && !locked && !props.contactsPage && (
        <Details
          contacts={contacts}
          prefill={prefill}
          {...props}
          local={owned}
          key={address + props.manage}
          address={address}
          remove={() => update("remove", address)}
          name={names[address] || ""}
          rename={rename}
          accountActions={
            <>
              <button onClick={() => setAction("Verify")}>
                Verify password
              </button>
              <button onClick={() => setAction("Change")}>
                Change password
              </button>
              <button onClick={() => setAction("Backup")}>
                Back up wallet
              </button>
            </>
          }
        />
      )}
      {props.manage && (
        <>
          <Panel title="Add wallet">
            <div className="walletActions walletAdd">
              <button onClick={() => setAction("Create")}>
                Create account
              </button>
              <button onClick={() => setAction("Restore")}>
                Restore from phrase
              </button>
              <button onClick={() => setAction("Import")}>
                Restore from backup
              </button>
              {address && (
                <button
                  onClick={() => {
                    setAdding(!adding);
                    setDraft("");
                    setError("");
                  }}
                >
                  {adding ? (
                    "Cancel"
                  ) : (
                    <>
                      <Plus size={15} />
                      Watch address
                    </>
                  )}
                </button>
              )}
            </div>
          </Panel>
          {(adding || !address) && (
            <Panel title="Watch a Mainnet address">
              <form
                className="walletForm"
                onSubmit={(e) => {
                  e.preventDefault();
                  if (!busy) void update("add", draft);
                }}
              >
                <input
                  aria-label="Public wallet address"
                  autoComplete="off"
                  spellCheck={false}
                  placeholder="mfcx1…"
                  value={draft}
                  onChange={(e) => {
                    const v = e.target.value.trim();
                    if (/^[a-z0-9]{0,64}$/.test(v)) setDraft(v);
                    else setError("Only a public mfcx address is accepted.");
                  }}
                />
                <button
                  className="primary"
                  disabled={busy || !/^mfcx1[a-z0-9]{59}$/.test(draft)}
                >
                  Add address
                </button>
              </form>
              <small>
                Only enter a public address. Never enter a seed phrase or
                private key. Addresses are saved locally. The selected address
                is queried at mf.life.
              </small>
            </Panel>
          )}
        </>
      )}
    </>
  );
}
