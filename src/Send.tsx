import { walletDialog } from "./walletDialog";
import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight } from "lucide-react";
import { coins } from "./data";
import type { ReactNode } from "react";
type Quote = {
  from: string;
  to: string;
  amount: string;
  fee: string;
  total: string;
  remaining: string;
  reserve: string;
  token: string;
};
type Receipt = {
  hash: string;
  from: string;
  to: string;
  amount: string;
  fee: string;
  paid: string | null;
  status: "Pending" | "Uncertain" | "Expired" | "Finalized" | "Failed";
  block: number | null;
  offline?: boolean;
};
const pending = (r: Receipt | null) =>
  r?.status === "Pending" || r?.status === "Uncertain";
function revoke(token: string) {
  void invoke("cancel_transfer", { token }).catch(() => {});
}
import type { Contact } from "./Contacts";
export function Send({
  contacts,
  prefill,
  address,
  receive,
}: {
  address: string;
  receive: ReactNode;
  contacts: Contact[];
  prefill: string;
}) {
  const [open, setOpen] = useState(!!prefill);
  const [to, setTo] = useState(prefill);
  const [estimate, setEstimate] = useState<{
    amount: string;
    fee: string;
    remaining: string;
  }>();
  const [calculating, setCalculating] = useState(false);
  const recipients = contacts.filter((c) => c.address !== address);
  const [amount, setAmount] = useState("");
  const [review, setReview] = useState<Quote>();
  const [copyStatus, setCopyStatus] = useState("");
  const [receipt, setReceipt] = useState<Receipt | null>(null);
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [refresh, setRefresh] = useState(0);
  const [offline, setOffline] = useState(false);
  const password = useRef<HTMLInputElement>(null);
  const locked = useRef(false);
  const active = useRef(false);
  useEffect(() => {
    active.current = true;
    return () => {
      active.current = false;
    };
  }, [address]);
  useEffect(() => {
    if (!review) return;
    return () => {
      revoke(review.token);
    };
  }, [review]);
  useEffect(() => {
    let live = true,
      timer: number;
    async function poll() {
      try {
        const r = await invoke<Receipt | null>("transfer_status", {
          topic: address,
        });
        if (!live) return;
        setReceipt(r);
        if (pending(r)) setOpen(false);
        setReady(true);
        setOffline(!!r?.offline);
        if (!pending(r)) return;
      } catch {
        if (!live) return;
        setOffline(true);
      }
      timer = window.setTimeout(poll, 12000);
    }
    void poll();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [address, refresh]);
  useEffect(() => {
    if (!review || busy) return;
    const expire = () => {
      setReview(undefined);
      setError("Review expired. Check the fee again.");
    };
    const timeout = window.setTimeout(expire, 120000);
    window.addEventListener("blur", expire);
    return () => {
      window.clearTimeout(timeout);
      window.removeEventListener("blur", expire);
    };
  }, [review, busy]);
  async function maximum() {
    if (!ready || offline || locked.current || pending(receipt) || !to) return;
    locked.current = true;
    setBusy(true);
    setCalculating(true);
    setError("");
    setEstimate(undefined);
    setAmount("");
    try {
      const result = await invoke<{
        amount: string;
        fee: string;
        remaining: string;
      }>("review_transfer", {
        from: address,
        to,
        amountText: "",
        maximum: true,
      });
      if (active.current) {
        setAmount(result.amount);
        setEstimate(result);
      }
    } catch (e) {
      setError(
        typeof e === "string" ? e : "Could not calculate MAX. Try again.",
      );
    } finally {
      locked.current = false;
      setBusy(false);
      setCalculating(false);
    }
  }
  function recipient(value: string) {
    setTo(value);
    if (estimate) setAmount("");
    setEstimate(undefined);
    setError("");
  }
  async function run(confirm: boolean) {
    if (locked.current || pending(receipt) || !ready) return;
    locked.current = true;
    setEstimate(undefined);
    setBusy(true);
    setError("");
    try {
      if (!confirm) {
        const q = await invoke<Quote>("review_transfer", {
          from: address,
          to,
          amountText: amount.replace(",", "."),
        });
        if (
          !active.current ||
          q.from !== address ||
          q.to !== to ||
          !document.hasFocus()
        ) {
          revoke(q.token);
          throw Error("Check the details again.");
        }
        setReview(q);
      } else if (review && password.current?.value) {
        const pass = password.current.value;
        password.current.value = "";
        const result = await walletDialog<Receipt>("confirm_transfer", {
          token: review.token,
          password: pass,
        });
        setReceipt(result);
        setReview(undefined);
        setAmount("");
        setTo("");
        setOpen(false);
        setRefresh((x) => x + 1);
      }
    } catch (e) {
      setError(
        typeof e === "string"
          ? e
          : "Unable to verify this transfer. Check the latest status.",
      );
      if (confirm) {
        setOpen(false);
        setReview(undefined);
        setReady(false);
        setRefresh((x) => x + 1);
      }
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  return (
    <div className="sendBody">
      {offline && (
        <small role="status">
          Status unavailable. Retrying… Do not repeat a pending payment.
        </small>
      )}
      {!open && (
        <div className="walletActions">
          {receive && !pending(receipt) && (
            <button
              className="primary"
              disabled={!ready || offline}
              onClick={() => {
                setError("");
                setOpen(true);
              }}
            >
              <ArrowUpRight size={16} /> Send
            </button>
          )}
          {receive}
        </div>
      )}
      {receipt && !open && (
        <div className="receipt">
          <div className="pair">
            <strong>
              {receipt.status}
              {receipt.block != null
                ? " · #" + receipt.block.toLocaleString("en-US")
                : ""}
            </strong>
            <b>{coins(receipt.amount)} MFC</b>
          </div>
          <small>
            To {contacts.find((c) => c.address === receipt.to)?.name}
          </small>
          <code>{receipt.to}</code>
          <small>Transaction hash</small>
          <code>{receipt.hash}</code>
          <button
            className="link"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(receipt.hash);
                setCopyStatus(receipt.hash);
              } catch {
                setCopyStatus("failed");
              }
            }}
          >
            {copyStatus === receipt.hash
              ? "Hash copied"
              : "Copy transaction hash"}
          </button>
          {copyStatus === "failed" && (
            <small role="alert">
              Clipboard unavailable. Select the hash to copy it.
            </small>
          )}
          <small>
            {receipt.paid != null ? "Paid fee" : "Estimated fee"} ·{" "}
            {coins(receipt.paid ?? receipt.fee)} MFC
          </small>
          {pending(receipt) && (
            <p role="status">
              Waiting for finality. Do not resend. Status checks resume when you
              reopen this account.
            </p>
          )}
          {receipt.status === "Failed" && (
            <small>
              The network finalized the block but the transfer failed. A fee may
              still apply.
            </small>
          )}
          {receipt.status === "Expired" && (
            <small>
              No matching transfer found before expiry. Check your history
              before retrying.
            </small>
          )}
        </div>
      )}
      {!pending(receipt) && open && (
        <>
          <small>From</small>
          <code>{address}</code>
          {!review ? (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void run(false);
              }}
            >
              {recipients.length > 0 && (
                <label>
                  Saved contact
                  <select
                    className="contactPicker"
                    disabled={busy}
                    value={recipients.some((c) => c.address === to) ? to : ""}
                    onChange={(e) => recipient(e.target.value)}
                  >
                    <option value="">Enter address manually</option>
                    {recipients.map((c) => (
                      <option key={c.address} value={c.address}>
                        {c.name} · {c.address.slice(0, 10)}…
                        {c.address.slice(-8)}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              <label>
                Recipient address
                <input
                  required
                  disabled={busy}
                  placeholder="mfcx1…"
                  pattern="mfcx1[a-z0-9]{59}"
                  autoComplete="off"
                  spellCheck={false}
                  value={to}
                  onChange={(e) => recipient(e.target.value.trim())}
                />
              </label>
              <label>
                Amount in MFC
                <input
                  required
                  disabled={busy}
                  inputMode="decimal"
                  autoComplete="off"
                  placeholder="0.00"
                  value={amount}
                  onChange={(e) => {
                    setEstimate(undefined);
                    setAmount(e.target.value.trim());
                  }}
                />
              </label>
              {estimate && (
                <small role="status">
                  Estimated fee · {coins(estimate.fee)} MFC · Remaining ·{" "}
                  {coins(estimate.remaining)} MFC
                </small>
              )}
              <div className="walletActions">
                <button
                  type="button"
                  disabled={!to || offline || !ready || busy}
                  onClick={() => void maximum()}
                >
                  {calculating ? "Calculating…" : "MAX"}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => {
                    setEstimate(undefined);
                    setAmount("0.000000000001");
                  }}
                >
                  Smallest unit
                </button>
                <small>
                  0.000000000001 MFC · New addresses need at least 0.001 MFC.
                </small>
              </div>
              <small>
                MAX reserves 0.001 MFC and the estimated fee. MAX and review
                send the addresses and amount to the Mainnet node for a fee
                estimate. Development preview. Use test accounts only.
              </small>
              <div className="walletActions">
                <button
                  className="primary"
                  disabled={!ready || offline || busy || !amount || !to}
                >
                  {busy && !calculating ? "Checking…" : "Review transfer"}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => {
                    setOpen(false);
                    setError("");
                  }}
                >
                  Cancel
                </button>
              </div>
            </form>
          ) : (
            <>
              <small>To</small>
              <code>{review.to}</code>
              <div className="rows">
                {[
                  ["Amount", review.amount],
                  ["Estimated fee", review.fee],
                  ["Total debit", review.total],
                  ["Remaining spendable", review.remaining],
                  ["Minimum reserve", review.reserve],
                ].map(([k, v]) => (
                  <div className="pair" key={k}>
                    <span>{k}</span>
                    <b>{coins(v)} MFC</b>
                  </div>
                ))}
              </div>
              {BigInt(review.fee) > BigInt(review.amount) && (
                <strong role="alert">
                  The estimated fee exceeds the amount you are sending.
                </strong>
              )}
              <small>
                Check both addresses and the amount in the system confirmation
                dialog. A confirmed transfer cannot be reversed. The fee is
                estimated and checked again before signing.
              </small>
              <label>
                Local password
                <input
                  type="password"
                  autoComplete="off"
                  disabled={busy}
                  ref={password}
                />
              </label>
              <div className="walletActions">
                <button
                  className="primary"
                  disabled={busy}
                  onClick={() => {
                    if (!password.current?.value) {
                      setError("Enter your local password.");
                      return;
                    }
                    void run(true);
                  }}
                >
                  {busy ? "Submitting…" : "Confirm and send"}
                </button>
                <button
                  disabled={busy}
                  onClick={() => {
                    setReview(undefined);
                    setError("");
                  }}
                >
                  Edit
                </button>
                <button
                  disabled={busy}
                  onClick={() => {
                    setReview(undefined);
                    setOpen(false);
                    setError("");
                  }}
                >
                  Cancel
                </button>
              </div>
            </>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
