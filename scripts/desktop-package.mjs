// Publish only a named, nonempty installer for the current native host.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { appendFileSync, readFileSync } from "node:fs";
import { basename } from "node:path";

const json = (path) => JSON.parse(readFileSync(path, "utf8"));
const { version } = json("package.json");
assert.match(version, /^\d+\.\d+\.\d+(-(dev|rc)\.\d+)?$/);
const lock = json("package-lock.json");
assert.equal(lock.version, version);
assert.equal(lock.packages[""].version, version);
for (const name of ["tauri", "tauri.linux", "tauri.macos"]) {
  const file = "src-tauri/" + name + ".conf.json";
  assert.equal(json(file).version, version, "Version mismatch in " + file);
}
for (const file of ["src-tauri/Cargo.toml", "src-tauri/Cargo.lock"]) {
  const match = readFileSync(file, "utf8").match(
    /^name = "mymfc"\r?\nversion = "([^"]+)"/m,
  );
  assert.equal(match?.[1], version, "Version mismatch in " + file);
}
const packages = {
  "win32-x64": ["nsis", "x64-setup.exe", "MZ"],
  "linux-x64": ["deb", "amd64.deb", "!<arch>\ndebian-binary"],
  "darwin-arm64": ["dmg", "aarch64.dmg", "koly"],
};
const host = process.platform + "-" + process.arch;
assert.ok(Object.hasOwn(packages, host), "Unsupported build host " + host);
const [folder, suffix, header] = packages[host];
const path =
  "src-tauri/target/release/bundle/" +
  folder +
  "/MyMFC_" +
  version +
  "_" +
  suffix;
if (process.argv.includes("--check-version")) {
  console.log("Expected installer", path);
} else {
  const bytes = readFileSync(path);
  assert.ok(
    bytes.length >= 512 && bytes.length <= 128 * 1024 * 1024,
    "Unexpected installer size",
  );
  const offset = folder === "dmg" ? bytes.length - 512 : 0;
  assert.equal(
    bytes.toString("latin1", offset, offset + header.length),
    header,
  );
  const digest = createHash("sha256").update(bytes).digest("hex");
  const line = digest + "  " + basename(path) + "\n";
  console.log(line);
  if (process.env.GITHUB_OUTPUT)
    appendFileSync(process.env.GITHUB_OUTPUT, "path=" + path + "\n");
  if (process.env.GITHUB_STEP_SUMMARY)
    appendFileSync(
      process.env.GITHUB_STEP_SUMMARY,
      "### " +
        host +
        "\n\nDevelopment build from " +
        process.env.GITHUB_SHA +
        "\n\nSHA-256\n\n    " +
        line,
    );
}
