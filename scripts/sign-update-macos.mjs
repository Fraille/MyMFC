// Run on the signing Mac, with a reviewed artifact and its independent CI digest.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { lstatSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const config = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json")));
const { version, plugins: { updater } } = config;
assert.equal(process.platform, "darwin");
assert.equal(updater.requireSignedVersion, true);
const [input, digest] = process.argv.slice(2);
assert.match(digest ?? "", /^[0-9a-f]{64}$/, "Pass the package path and CI SHA-256");
const file = resolve(input);
const name = basename(file);
const windows = name === `MyMFC_${version}_x64-setup.exe`;
const companion = name === "mymfc-mining_1.10.4-1_amd64.deb";
const signedVersion = companion ? "1.10.4-1" : version;
assert(companion || windows || ["amd64.deb", "aarch64.dmg"].some(s => name === `MyMFC_${version}_${s}`));
const stat = lstatSync(file);
assert(stat.isFile() && stat.size >= 512 && stat.size <= 128 * 1024 ** 2);
function checkedBytes() {
  const data = readFileSync(file);
  assert.equal(createHash("sha256").update(data).digest("hex"), digest);
  return data;
}
checkedBytes();
const decode = s => Buffer.from(s, "base64");
const pub = decode(decode(updater.pubkey).toString().split("\n")[1]);
assert.equal(pub.length, 42);
const publicKey = createPublicKey({
  key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), pub.subarray(10)]),
  format: "der", type: "spki",
});
const secret = execFileSync("/usr/bin/security", [
  "find-generic-password", "-s", "com.fraille.mymfc.updater", "-a", "MyMFC", "-w",
], { encoding: "utf8" }).trim();
execFileSync(join(root, "node_modules/.bin/tauri"), [
  "signer", "sign", "--app-version", signedVersion, file,
], {
  stdio: "ignore",
  env: { PATH: process.env.PATH, HOME: process.env.HOME,
    TAURI_SIGNING_PRIVATE_KEY: secret, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" },
});
const signature = readFileSync(file + ".sig", "utf8").trim();
const [, encoded, line, global] = decode(signature).toString().split("\n");
const packet = decode(encoded);
assert.equal(packet.subarray(0, 2).toString(), "ED");
assert(packet.subarray(2, 10).equals(pub.subarray(2, 10)));
const comment = line.slice("trusted comment: ".length);
assert(line.startsWith("trusted comment: timestamp:"));
assert.deepEqual(comment.split("\t").slice(1), ["file:" + name, "version:" + signedVersion]);
const sig = packet.subarray(10);
assert(verify(null, createHash("blake2b512").update(checkedBytes()).digest(), publicKey, sig));
assert(verify(null, Buffer.concat([sig, Buffer.from(comment)]), publicKey, decode(global)));
if (windows) {
  const url = `https://github.com/Fraille/MyMFC/releases/download/v${version}/${name}`;
  writeFileSync(join(dirname(file), "latest.json"), JSON.stringify({
    version, notes: "MyMFC for Windows x64", platforms: { "windows-x86_64": { signature, url } },
  }, null, 2) + "\n");
}
console.log("Verified", name);
