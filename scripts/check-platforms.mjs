// Check the target runtime graph. Proc macros use the build host's libraries.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const cwd = fileURLToPath(new URL("../src-tauri/", import.meta.url));
const windows = [
  "windows",
  "windows-sys",
  "webview2-com",
  "tauri-plugin-updater",
];
const targets = {
  "x86_64-pc-windows-msvc": windows,
  "x86_64-unknown-linux-gnu": ["gtk", "webkit2gtk", "libappindicator"],
  "aarch64-apple-darwin": ["objc2-app-kit", "objc2-web-kit"],
};
for (const [target, expected] of Object.entries(targets)) {
  const tree = execFileSync(
    "cargo",
    [
      "tree",
      "--locked",
      "--target",
      target,
      "--edges",
      "normal,no-proc-macro",
      "--prefix",
      "none",
      "--color",
      "never",
    ],
    { cwd, encoding: "utf8" },
  );
  const crates = new Set(tree.split(/\r?\n/).map((line) => line.split(" ")[0]));
  for (const name of Object.values(targets).flat()) {
    assert.equal(
      crates.has(name),
      expected.includes(name),
      target + " unexpected dependency selection for " + name,
    );
  }
  console.log(target, "runtime dependencies OK");
}

const src = new URL("../src-tauri/src/", import.meta.url);
for (const name of readdirSync(src, { recursive: true })) {
  const path = name.replaceAll("\\", "/");
  if (!path.endsWith(".rs") || /^platform\/windows[./]/.test(path)) continue;
  const code = readFileSync(new URL(path, src), "utf8");
  assert.doesNotMatch(
    code,
    /\b(?:windows_sys|windows)::(?!\*)|os::windows|\.hwnd\(|\.share_mode\(|\.exe"/,
    path,
  );
}
console.log("Shared Rust sources passed Windows API checks");
