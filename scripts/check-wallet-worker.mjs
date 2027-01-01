// Offline smoke test. Use only a freshly built MyMFC executable.
// No profile, live address, network request, transaction submission or file writes.
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";
import assert from "node:assert/strict";
if (!process.argv[2]) throw Error("Pass the path to the built mymfc.exe");
const exe = resolve(process.argv[2]);
function run(op, reject = false, worker = exe) {
  const input =
    typeof op === "string" && op !== "Generate" ? op : JSON.stringify(op);
  const child = spawnSync(worker, ["--wallet-worker-v1"], {
    windowsHide: true,
    env: {},
    timeout: 30000,
    maxBuffer: 16384,
    input,
    encoding: "utf8",
  });
  if (child.error) throw Error("Worker launch failed or timed out");
  assert.equal(child.stderr.length, 0);
  assert.equal(child.status, reject ? 1 : 0);
  if (reject) {
    assert.equal(child.stdout.length, 0);
    return;
  }
  try {
    return JSON.parse(child.stdout);
  } catch {
    throw Error("Invalid worker output");
  }
}
run("{", true);
run("x".repeat(16385), true);
run({ Unknown: [] }, true);
const first = "first fixture password";
const next = "changed fixture password";
const pass = "backup fixture password";
const words = run("Generate").Phrase;
assert.ok(words.split(" ").length === 12);
const a = run({ Preview: words }).Address;
assert.ok(/^mfcx1[a-z0-9]{59}$/.test(a));
const row = run({ Import: [words, a, first] }).Sealed;
assert.equal(run({ Verify: [row, a, first] }), "Verified");
run({ Verify: [row, a, next] }, true);
const rotated = run({ Rotate: [row, a, first, next] }).Sealed;
run({ Verify: [rotated, a, first] }, true);
const backup = run({ Export: [rotated, a, next, pass] }).Backup;
assert.ok(run({ Inspect: [backup, pass] }).Address === a);
const restored = run({ Restore: [backup, a, pass, first] }).Sealed;
assert.equal(run({ Verify: [restored, a, first] }), "Verified");
// Optional second trusted build. Exchange synthetic v1 data entirely in memory.
if (process.argv[3]) {
  const previous = resolve(process.argv[3]);
  const previousRun = (op) => run(op, false, previous);
  const portable = "portable fixture · café";
  const legacy = previousRun({ Restore: [backup, a, pass, portable] }).Sealed;
  assert.equal(previousRun({ Verify: [legacy, a, portable] }), "Verified");
  const fromLegacy = previousRun({ Export: [legacy, a, portable, pass] }).Backup;
  assert.ok(run({ Inspect: [fromLegacy, pass] }).Address === a);
  const roundTrip = run({ Restore: [fromLegacy, a, pass, next] }).Sealed;
  assert.equal(run({ Verify: [roundTrip, a, next] }), "Verified");
  console.log("Both builds restored the same synthetic account.");
}
backup[backup.length - 1] ^= 1;
run({ Inspect: [backup, pass] }, true);
// Public destination vector and impossible all-zero offline checkpoint.
const payment = {
  tx: {
    from: a,
    to: "mfcx1qpnfxw737dc8pmu8h5ge3tea4n8tp9fr07qr70fjk9e7ddp9a4uhy7av9w2",
    value: 1,
  },
  nonce: 0,
  number: 1,
  head: Array(32).fill(0),
};
run({ Sign: [restored, a, first, { ...payment, payload: [] }] }, true);
run(
  {
    Sign: [
      restored,
      a,
      first,
      { ...payment, tx: { ...payment.tx, from: payment.tx.to } },
    ],
  },
  true,
);
assert.equal(run({ Sign: [restored, a, first, payment] }).Signature.length, 64);
console.log("Isolated wallet operations passed. No broadcast.");
