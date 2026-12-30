import { useState } from "react";
import {
  WalletCards,
  Pickaxe,
  Network,
  Users,
  Blocks,
  ArrowRight,
} from "lucide-react";
import mark from "./assets/mymfc.png";
import "./features.css";

const options = [
  ["wallet", "Wallet", "Accounts, transfers and contacts", WalletCards],
  ["mining", "Mining", "Dashboard, hardware, history, node and logs", Pickaxe],
  ["overview", "Network overview", "Mainnet activity and charts", Network],
  ["miners", "Miners", "Public miner rankings", Users],
  ["blocks", "Blocks", "Latest blocks on Mainnet", Blocks],
] as const;

export type Feature = (typeof options)[number][0];
export type Layout = { visible: Feature[]; home: Feature | "default" };
const all = options.map(([id]) => id);
export const fullLayout: Layout = { visible: all, home: "default" };
export function automaticHome(visible: Feature[], unix: boolean) {
  if (!unix && visible.includes("mining")) return "mining";
  return all.find((id) => visible.includes(id));
}
const storage = "mymfc-layout";
export function readLayout(): Layout | null {
  try {
    const value = JSON.parse(localStorage.getItem(storage) || "null");
    if (!Array.isArray(value?.visible)) return null;
    const visible = all.filter((id) => value.visible.includes(id));
    return visible.length
      ? { visible, home: visible.includes(value.home) ? value.home : "default" }
      : null;
  } catch {
    return null;
  }
}

export function Features({
  initial,
  apply,
  unix,
  warning,
}: {
  initial: Layout | null;
  apply: (layout: Layout) => void;
  unix: boolean;
  warning?: string;
}) {
  const [layout, setLayout] = useState<Layout>(initial ?? fullLayout);
  const [error, setError] = useState("");
  const welcome = !initial;
  const { visible, home } = layout;
  function change(next: Feature[], start = home) {
    setLayout({
      visible: next,
      home: start !== "default" && next.includes(start) ? start : "default",
    });
    setError("");
  }
  function finish() {
    try {
      localStorage.setItem(storage, JSON.stringify(layout));
    } catch {
      setError("Could not save your layout on this device.");
      return;
    }
    apply(layout);
  }
  return (
    <div className={welcome ? "firstRun" : ""}>
      <div className="featurePicker">
        {welcome && (
          <>
            <img src={mark} alt="MyMFC" />
            <h1>Welcome to MyMFC</h1>
            {warning && <div role="alert">{warning}</div>}
          </>
        )}
        <p>
          {welcome
            ? "Choose what to show. You can change this later in Settings → Appearance."
            : "Choose what appears in the sidebar. Hidden sections keep their data and notification settings."}
        </p>
        <div className="featureShortcuts">
          <button type="button" onClick={() => change(["wallet"])}>
            Wallet only
          </button>
          <button type="button" onClick={() => change(all, "default")}>
            Show all
          </button>
        </div>
        <div className="featureGrid">
          {options.map(([id, title, description, Icon]) => (
            <label key={id}>
              <Icon size={20} />
              <span>
                {title}
                <small>{description}</small>
              </span>
              <input
                type="checkbox"
                aria-label={title}
                checked={visible.includes(id)}
                onChange={(e) =>
                  change(
                    e.target.checked
                      ? [...visible, id]
                      : visible.filter((x) => x !== id),
                  )
                }
              />
            </label>
          ))}
        </div>
        <div className="featureBottom">
          <label>
            Start page
            <select
              value={home}
              onChange={(e) =>
                change(visible, e.target.value as Layout["home"])
              }
            >
              <option value="default">
                Automatic (
                {automaticHome(visible, unix) === "mining"
                  ? "Dashboard"
                  : (options.find(
                      ([id]) => id === automaticHome(visible, unix),
                    )?.[1] ?? "Settings")}
                )
              </option>
              {options
                .filter(([id]) => visible.includes(id))
                .map(([id, title]) => (
                  <option key={id} value={id}>
                    {id === "mining" ? "Dashboard" : title}
                  </option>
                ))}
            </select>
          </label>
          <button
            type="button"
            className="primary"
            disabled={!visible.length}
            onClick={finish}
          >
            {welcome ? "Continue" : "Save layout"} <ArrowRight size={16} />
          </button>
        </div>
        {!visible.length && (
          <small role="alert">Choose at least one section.</small>
        )}
        {error && (
          <small role="alert">
            {error}{" "}
            {welcome && (
              <button onClick={() => apply(layout)}>
                Continue without saving
              </button>
            )}
          </small>
        )}
        <small>
          Showing or hiding mining controls does not start or stop mining.
        </small>
      </div>
    </div>
  );
}
