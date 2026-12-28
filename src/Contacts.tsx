import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowUpRight, Plus } from "lucide-react";
import { Panel } from "./panels";
export type Contact = { name: string; address: string };
type Props = {
  watchOnly: boolean;
  contacts: Contact[];
  sender: string;
  update: (rows: Contact[]) => void;
  send: (address: string) => void;
};
export function Contacts({ watchOnly, contacts, sender, update, send }: Props) {
  const [mode, setMode] = useState<"add" | "rename" | "remove">();
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [query, setQuery] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  function edit(action: typeof mode, c?: Contact) {
    setName(c?.name ?? "");
    setAddress(c?.address ?? "");
    setMode(action);
    setError("");
  }
  async function save() {
    if (busy || !mode) return;
    setBusy(true);
    setError("");
    try {
      update(
        await invoke<Contact[]>("wallet_contacts", {
          action: mode,
          name: name.trim(),
          address,
        }),
      );
      edit(undefined);
      setQuery("");
    } catch (e) {
      setError(typeof e === "string" ? e : "Could not update contacts.");
    } finally {
      setBusy(false);
    }
  }
  const filtered = contacts.filter((c) =>
    (c.name + " " + c.address)
      .toLowerCase()
      .includes(query.trim().toLowerCase()),
  );
  if (mode)
    return (
      <Panel
        title={
          mode === "remove"
            ? "Remove contact"
            : mode === "add"
              ? "Add contact"
              : "Rename contact"
        }
      >
        <form
          className="localAccount"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          {mode === "remove" ? (
            <strong>{name}</strong>
          ) : (
            <label>
              Contact name
              <input
                autoComplete="off"
                required
                maxLength={48}
                disabled={busy}
                value={name}
                onChange={(e) => setName(e.target.value)}
              />
            </label>
          )}
          {mode === "add" ? (
            <label>
              Mainnet address
              <input
                required
                spellCheck={false}
                autoComplete="off"
                placeholder="mfcx1…"
                disabled={busy}
                value={address}
                onChange={(e) => {
                  const v = e.target.value.trim();
                  if (/^[a-z0-9]{0,64}$/.test(v)) {
                    setAddress(v);
                    setError("");
                  } else {
                    setAddress("");
                    setError("Enter a public Mainnet address only.");
                  }
                }}
              />
            </label>
          ) : (
            <code>{address}</code>
          )}
          <small>
            {mode === "remove"
              ? "This removes only the local contact. Wallets and mining payouts stay unchanged."
              : "Verify the full public address. Names are stored locally and may be shared by different contacts."}
          </small>
          {error && <p role="alert">{error}</p>}
          <div className="walletActions">
            <button
              className={mode === "remove" ? "danger" : "primary"}
              disabled={busy || !name.trim() || !address}
            >
              {mode === "remove" ? "Confirm removal" : "Save contact"}
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => edit(undefined)}
            >
              Cancel
            </button>
          </div>
        </form>
      </Panel>
    );
  return (
    <Panel
      title={"Address book · " + contacts.length}
      action={
        <button onClick={() => edit("add")}>
          <Plus size={15} />
          Add contact
        </button>
      }
    >
      <div className="localAccount">
        <small>
          Saved on this computer · Mainnet only.{" "}
          {watchOnly
            ? "Public addresses only."
            : sender
              ? "Check the full address before sending."
              : "Select a local wallet to send MFC."}
        </small>
        {contacts.length > 0 && (
          <input
            type="search"
            aria-label="Search contacts"
            placeholder="Search name or address"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        )}
      </div>
      {!filtered.length && (
        <p>{contacts.length ? "No matching contacts." : "No contacts yet."}</p>
      )}
      {filtered.map((c) => (
        <div className="walletSetting contactRow" key={c.address}>
          <div>
            <strong>{c.name}</strong>
            <code>{c.address}</code>
          </div>
          <div className="walletActions">
            {sender && sender !== c.address && (
              <button onClick={() => send(c.address)}>
                <ArrowUpRight size={15} />
                Send
              </button>
            )}
            <button onClick={() => edit("rename", c)}>Rename</button>
            <button className="link" onClick={() => edit("remove", c)}>
              Remove
            </button>
          </div>
        </div>
      ))}
    </Panel>
  );
}
