import { useEffect, useState, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Panel } from "./panels";

export type Action = "Create" | "Restore" | "Verify";
type Props = {
  action: Action;
  address: string;
  close: () => void;
  done: (address: string) => void;
};

export function LocalAccount({ action, address, close, done }: Props) {
  const [step, setStep] = useState(
    action === "Verify" ? "verify" : action === "Restore" ? "restore" : "start",
  );
  const [words, setWords] = useState("");
  const [expected, setExpected] = useState(address);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const phrase = useRef<HTMLInputElement>(null);
  const password = useRef<HTMLInputElement>(null);
  const repeat = useRef<HTMLInputElement>(null);
  const mounted = useRef(false);
  const leave = useRef(close);
  useEffect(() => {
    leave.current = close;
  }, [close]);
  useEffect(() => {
    mounted.current = true;
    const dismiss = () => {
      if (!busy) leave.current();
    };
    const timer = window.setTimeout(dismiss, 300000);
    window.addEventListener("blur", dismiss);
    return () => {
      mounted.current = false;
      window.clearTimeout(timer);
      window.removeEventListener("blur", dismiss);
    };
  }, [busy, step]);
  const sealing = step === "confirm" || step === "protect";
  async function submit() {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      if (step === "start") {
        const text = await invoke<string>("new_phrase");
        if (!mounted.current || !document.hasFocus()) {
          close();
          return;
        }
        const id = await invoke<string>("preview_phrase", { phrase: text });
        if (!mounted.current || !document.hasFocus()) {
          close();
          return;
        }
        setExpected(id);
        setWords(text);
        setStep("write");
        return;
      }
      if (step === "write") {
        setWords("");
        setStep("confirm");
        return;
      }
      if (step === "restore") {
        const text = phrase
          .current!.value.trim()
          .toLowerCase()
          .replace(/\s+/g, " ");
        const id = await invoke<string>("preview_phrase", { phrase: text });
        if (!mounted.current || !document.hasFocus()) {
          close();
          return;
        }
        setExpected(id);
        setWords(text);
        setStep("protect");
        return;
      }
      const pass = password.current!.value;
      if (step === "verify") {
        await invoke("check_local_account", { address, password: pass });
        setStep("verified");
        return;
      }
      if (pass !== repeat.current!.value) {
        setError("Passwords do not match.");
        return;
      }
      if ([...pass].length < 12 || [...pass].length > 256 || !pass.trim()) {
        setError("Use 12 to 256 characters.");
        return;
      }
      const text =
        step === "confirm"
          ? phrase.current!.value.trim().toLowerCase().replace(/\s+/g, " ")
          : words;
      const saved = await invoke<string>("save_local_account", {
        expected,
        phrase: text,
        password: pass,
      });
      setWords("");
      if (mounted.current) done(saved);
    } catch {
      if (!document.hasFocus()) {
        close();
        return;
      }
      setError(
        step === "verify"
          ? "Password or local account could not be verified."
          : step === "restore"
            ? "Check the English phrase, checksum and word order."
            : step === "start"
              ? "Could not create a recovery phrase."
              : "Account not saved. Check your phrase and make sure this account is not already stored.",
      );
    } finally {
      setBusy(false);
    }
  }
  return (
    <Panel
      title={
        action === "Verify" ? "Check local password" : action + " local account"
      }
      action={<small>Mainnet · Sr25519</small>}
    >
      <form
        className="localAccount"
        key={step}
        autoComplete="off"
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        {step === "start" && (
          <>
            <p>
              MyMFC will generate 12 recovery words on this computer. Have paper
              ready before continuing.
            </p>
            <small>
              Development preview. Test with an empty account. Transfers use real
              Mainnet funds.
            </small>
          </>
        )}
        {step === "write" && (
          <>
            <p>
              Write down the words in order. Anyone with this phrase can control
              your funds. Never share it.
            </p>
            <ol>
              {words.split(" ").map((w, i) => (
                <li key={i}>
                  <small>{i + 1}</small>
                  {w}
                </li>
              ))}
            </ol>
            <small>
              You will need to enter all 12 words again. This phrase cannot be
              displayed later.
            </small>
          </>
        )}
        {(step === "restore" || step === "confirm") && (
          <label>
            {step === "restore"
              ? "English recovery phrase"
              : "Re-enter all 12 words"}
            <input
              type="password"
              ref={phrase}
              required
              autoComplete="off"
              spellCheck={false}
              maxLength={512}
              autoCapitalize="none"
            />
          </label>
        )}
        {step === "restore" && (
          <small>
            Standard English Sr25519 account only. No derivation path or extra
            passphrase. Use an empty test account during development.
          </small>
        )}
        {(sealing || step === "verify") && (
          <>
            <div>
              <small>
                {sealing
                  ? "Confirm the Mainnet address before saving"
                  : "Local account"}
              </small>
              <code>{expected}</code>
            </div>
            <label>
              {sealing ? "New local password" : "Local password"}
              <input
                type="password"
                required
                ref={password}
                autoComplete="off"
                maxLength={256}
              />
            </label>
            {sealing && (
              <>
                <label>
                  Repeat password
                  <input
                    type="password"
                    required
                    ref={repeat}
                    autoComplete="off"
                    maxLength={256}
                  />
                </label>
                <small>
                  Use at least 12 characters. This password encrypts your local
                  copy. Keep the recovery phrase offline. Saving looks up this
                  public address at mf.life and leaves mining unchanged.
                </small>
              </>
            )}
          </>
        )}
        {step === "verified" && (
          <p role="status">Password verified. The account remains locked.</p>
        )}
        {error && <p role="alert">{error}</p>}
        <div className="walletActions">
          {step !== "verified" && (
            <button className="primary" disabled={busy}>
              {busy
                ? "Working…"
                : step === "start"
                  ? "Generate 12 words"
                  : step === "write"
                    ? "I wrote them down"
                    : step === "restore"
                      ? "Preview address"
                      : step === "verify"
                        ? "Check password"
                        : "Encrypt and save"}
            </button>
          )}
          <button type="button" disabled={busy} onClick={close}>
            {step === "verified" ? "Done" : "Cancel"}
          </button>
        </div>
        {step !== "verified" && (
          <small>
            Keep this window focused. The form closes on focus loss or after
            five minutes.
          </small>
        )}
      </form>
    </Panel>
  );
}
