import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Copy, Plus, QrCode, Check } from "lucide-react";
import { Panel, Empty } from "./panels";
import { usePoll, coins, short } from "./data";
import "./wallet.css";
import { Send } from "./Send";
import { LocalAccount, type Action } from "./LocalAccount";

type Activity = {
  address: string;
  total: string;
  reserved: string;
  available: string;
  events: {
    block: number;
    kind: string;
    direction: "In" | "Out" | "Self";
    amount: string;
    status: string;
    time: string;
  }[];
};
type Props = {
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
  local,
  address,
  active,
  payout,
  setPayout,
  remove,
}: { local: boolean; address: string; remove: () => Promise<void> } & Omit<
  Props,
  "privacy"
>) {
  const [confirmation, setConfirmation] = useState<"payout" | "remove" | null>(
    null,
  );
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const request = usePoll<Activity>("wallet_activity", 60, address);
  const value = request?.value?.address === address ? request.value : undefined;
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
      <section className="walletTotals">
        {(
          [
            ["Total balance", value?.total],
            ["Spendable", value?.available],
            ["Reserved", value?.reserved],
          ] as const
        ).map(([name, n]) => (
          <div key={name}>
            <small>{name}</small>
            <strong>
              {coins(n)} <small>MFC</small>
            </strong>
          </div>
        ))}
      </section>
      {local && <Send address={address} />}
      <Panel
        title="Receive MFC"
        action={
          <small>
            {current
              ? "Mining payout address"
              : local
                ? "Local account"
                : "Watch only"}
          </small>
        }
      >
        <div className="walletReceive">
          <Receive address={address} />
          <div className="walletInfo">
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
              {!current && (
                <>
                  <button
                    disabled={active || busy}
                    onClick={() => setConfirmation("payout")}
                  >
                    Use for mining
                  </button>
                  {!local && (
                    <button
                      className="link"
                      disabled={busy}
                      onClick={() => setConfirmation("remove")}
                    >
                      Remove
                    </button>
                  )}
                </>
              )}
            </div>
            {message && <small role="status">{message}</small>}
            {active && !current && (
              <small>Stop mining before changing the payout address.</small>
            )}
            <small>
              Receive native MFC on Mainnet only. Verify that you control this
              address.{" "}
              {local
                ? "Your local account is encrypted."
                : "Keys stay in your external wallet."}
            </small>
          </div>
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
      </Panel>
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
        {!value ? (
          <Empty>
            {request?.error
              ? "Could not verify Mainnet data. Retrying…"
              : "Loading account…"}
          </Empty>
        ) : !value.events.length ? (
          <Empty>No recent native MFC activity.</Empty>
        ) : (
          <div className="scroll">
            <table>
              <thead>
                <tr>
                  <th>Time</th>
                  <th>Block</th>
                  <th>Event</th>
                  <th>Amount · MFC</th>
                  <th>Status</th>
                </tr>
              </thead>
              <tbody>
                {value.events.map((e, i) => (
                  <tr key={i}>
                    <td>
                      {new Date(e.time).toLocaleString("en-GB", {
                        day: "2-digit",
                        month: "short",
                        hour: "2-digit",
                        minute: "2-digit",
                      })}
                    </td>
                    <td>#{e.block.toLocaleString("en-US")}</td>
                    <td>
                      {e.direction} · {e.kind}
                    </td>
                    <td>
                      {e.direction === "In"
                        ? "+"
                        : e.direction === "Out"
                          ? "−"
                          : ""}
                      {coins(e.amount)}
                    </td>
                    <td>{e.status}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <small>
          Native MFC events from the latest 30 Explorer entries. Deposits may
          include mining rewards.
        </small>
      </Panel>
    </>
  );
}
export function Wallet(props: Props) {
  const [local, setLocal] = useState<string[]>([]);
  const [action, setAction] = useState<Action>();
  const [stored, setStored] = useState<string[]>([]);
  const [selected, setSelected] = useState("");
  const [draft, setDraft] = useState("");
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const all = [...new Set([props.payout, ...local, ...stored].filter(Boolean))];
  const address = all.includes(selected) ? selected : all[0];
  const owned = local.includes(address);
  useEffect(() => {
    if (props.privacy) setAction(undefined);
  }, [props.privacy]);
  useEffect(() => {
    let current = true;
    invoke<string[]>("local_accounts")
      .then((a) => {
        if (current) setLocal(a);
      })
      .catch(() => {
        if (current) setError("Local accounts unavailable.");
      });
    invoke<string[]>("watch_accounts", { action: "list", address: "" })
      .then((a) => {
        if (current) setStored(a);
      })
      .catch(() => {
        if (current) setError("Watch list unavailable.");
      });
    return () => {
      current = false;
    };
  }, []);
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
  if (props.privacy)
    return (
      <Empty>Disable privacy mode to view wallet addresses and balances.</Empty>
    );
  if (action)
    return (
      <LocalAccount
        action={action}
        address={address ?? ""}
        close={() => setAction(undefined)}
        done={(a) => {
          setLocal((prev) => [...new Set([...prev, a])]);
          setSelected(a);
          setAction(undefined);
          setAdding(false);
          setDraft("");
          setError("");
        }}
      />
    );
  return (
    <>
      <section className="walletBar">
        <div className="walletActions">
          <QrCode size={16} />
          <small>
            Mainnet ·{" "}
            {owned ? "Local · Locked" : address ? "Watch only" : "No account"}
          </small>
        </div>
        <div className="walletActions">
          {address && (
            <select
              aria-label="Wallet address"
              value={address}
              disabled={busy}
              onChange={(e) => {
                setSelected(e.target.value);
                setError("");
              }}
            >
              {all.map((a) => (
                <option key={a} value={a}>
                  {a === props.payout
                    ? "Payout · "
                    : local.includes(a)
                      ? "Local · "
                      : ""}
                  {short(a)}
                </option>
              ))}
            </select>
          )}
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
      </section>
      <section className="walletActions">
        <button onClick={() => setAction("Create")}>Create account</button>
        <button onClick={() => setAction("Restore")}>
          Restore from phrase
        </button>
        {owned && (
          <button onClick={() => setAction("Verify")}>Verify password</button>
        )}
      </section>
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
            Only enter a public address. Never enter a seed phrase or private
            key. Addresses are saved locally. The selected address is queried at
            mf.life.
          </small>
        </Panel>
      )}
      {error && <div role="alert">{error}</div>}
      {address && (
        <Details
          local={owned}
          key={address}
          address={address}
          active={props.active}
          payout={props.payout}
          setPayout={props.setPayout}
          remove={() => update("remove", address)}
        />
      )}
    </>
  );
}
