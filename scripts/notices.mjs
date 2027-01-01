import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
const read = (p) => readFileSync(p, "utf8");
const names = [];
const texts = new Map();
function collect(name, dir, license) {
  const files = readdirSync(dir).filter((p) =>
    /^(licen[cs]e|notice|copyright|copying|unlicense)([-._].*)?$/i.test(p),
  );
  const ids = [];
  if (!files.length) {
    const key =
      /^(objc2(?:-[a-z-]+)?|block2|dispatch2) /.test(name) &&
      license.includes("MIT")
        ? "objc2"
        : name.startsWith("impl-trait-for-tuples ") ||
            ([
              "libappindicator-sys 0.10.0",
              "tauri-plugin 2.8.1",
              "tauri-plugin-updater 2.14.1",
            ].includes(name) &&
              license === "Apache-2.0 OR MIT")
          ? "Apache-2.0"
          : ["dlopen2 0.8.2", "dlopen2_derive 0.4.3"].includes(name) &&
              license === "MIT"
            ? "dlopen2"
            : name.startsWith("bitcoin_hashes ")
              ? "CC0-1.0"
              : name.startsWith("substrate-bip39 ")
                ? "substrate-bip39"
                : name.startsWith("getrandom_or_panic ")
                  ? "getrandom_or_panic"
                  : name.startsWith("webview2-com")
                    ? "webview2-rs"
                    : name.startsWith("selectors ")
                      ? "MPL-2.0"
                      : name.startsWith("alloc-stdlib ")
                        ? "rust-alloc-no-stdlib"
                        : null;
    if (!key) throw new Error("Review missing license: " + name);
    const content = read("docs/licenses/" + key + ".txt")
      .replaceAll("\r", "")
      .trim();
    if (!texts.has(content)) texts.set(content, texts.size + 1);
    ids.push(texts.get(content));
  }
  for (const file of files) {
    const content = read(join(dir, file)).replaceAll("\r", "").trim();
    if (!texts.has(content)) texts.set(content, texts.size + 1);
    ids.push(texts.get(content));
  }
  names.push(
    [
      name,
      license,
      ids.length ? "[" + ids.join(", ") + "]" : "[see upstream package]",
    ].join("  "),
  );
  if (!ids.length) console.warn("Review upstream notice:", name, license);
}
for (const [dir, item] of Object.entries(
  JSON.parse(read("package-lock.json")).packages,
)) {
  if (!dir || item.dev || !existsSync(dir)) continue;
  collect(
    dir.split("node_modules/").at(-1) + " " + item.version,
    dir,
    item.license,
  );
}
const meta = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--format-version",
      "1",
      "--locked",
      "--filter-platform",
      process.platform === "linux"
        ? "x86_64-unknown-linux-gnu"
        : process.platform === "darwin"
          ? "aarch64-apple-darwin"
          : "x86_64-pc-windows-msvc",
      "--manifest-path",
      "src-tauri/Cargo.toml",
    ],
    { maxBuffer: 64 * 1024 * 1024 },
  ),
);
for (const p of meta.packages) {
  if (!p.source) continue;
  collect(p.name + " " + p.version, dirname(p.manifest_path), p.license);
}
writeFileSync(
  ["linux", "darwin"].includes(process.platform)
    ? `docs/licenses/dependencies-${process.platform}.txt`
    : "docs/licenses/dependencies.txt",
  [...names.sort(), ...Array.from(texts, ([t, id]) => "\n[" + id + "]\n" + t)]
    .join("\n")
    .replace(/[ \t]+$/gm, "") + "\n",
);
