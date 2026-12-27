import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight } from "lucide-react";
import { coins } from "./data";
import { Panel } from "./panels";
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
export function Send({ address }: { address: string }) {
  const [open, setOpen] = useState(false);
  const [to, setTo] = useState("");
  const [amount, setAmount] = useState("");
  const [review, setReview] = useState<Quote>();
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
  async function run(confirm: boolean) {
    if (locked.current || pending(receipt) || !ready) return;
    locked.current = true;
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
        const result = await invoke<Receipt>("confirm_transfer", {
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
    <Panel title="Send MFC" action={<small>Mainnet · Local account</small>}>
      <div className="sendBody">
        {offline && (
          <small role="status">
            Status unavailable. Retrying… Do not repeat a pending payment.
          </small>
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
            <small>To</small>
            <code>{receipt.to}</code>
            <small>Transaction hash</small>
            <code>{receipt.hash}</code>
            <small>
              {receipt.paid != null ? "Paid fee" : "Estimated fee"} ·{" "}
              {coins(receipt.paid ?? receipt.fee)} MFC
            </small>
            {pending(receipt) && (
              <p role="status">
                Waiting for finality. Do not resend. Status checks resume when
                you reopen this account.
              </p>
            )}
            {receipt.status === "Failed" && (
              <small>
                The network finalized the block but the transfer failed. A fee
                may still apply.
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
        {!pending(receipt) &&
          (!open ? (
            <button
              className="primary"
              disabled={!ready || offline}
              onClick={() => {
                setError("");
                setOpen(true);
              }}
            >
              <ArrowUpRight size={16} />
              New transfer
            </button>
          ) : (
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
                      onChange={(e) => setTo(e.target.value.trim())}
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
                      onChange={(e) => setAmount(e.target.value.trim())}
                    />
                  </label>
                  <div className="walletActions">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => setAmount("0.000000000001")}
                    >
                      Smallest unit
                    </button>
                    <small>
                      0.000000000001 MFC · New addresses need at least 0.001
                      MFC.
                    </small>
                  </div>
                  <small>
                    Reviewing sends the addresses and amount to the Mainnet node
                    for a fee estimate. Development preview. Use test accounts
                    only.
                  </small>
                  <div className="walletActions">
                    <button
                      className="primary"
                      disabled={!ready || offline || busy || !amount || !to}
                    >
                      {busy ? "Checking…" : "Review transfer"}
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
                    Check both addresses and the amount in the Windows
                    confirmation dialog. A confirmed transfer cannot be
                    reversed. The fee is estimated and checked again before
                    signing.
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
          ))}
        {error && <p role="alert">{error}</p>}
      </div>
    </Panel>
  );
}
