# MyMFC 0.5.0 wallet security review

Developer review on Windows x64, 2026-12-27. Keep the preview limited to empty development accounts. Independent review remains outstanding.

## Scope and findings

| Area | Finding and action | Verification |
| --- | --- | --- |
| Recovery and custody | HTML length limits could silently truncate pasted credentials. Removed truncation and retained validation of complete input. Checked phrase checksum, address derivation, random salt and nonce, Argon2id and authenticated encryption. | Public Sr25519 vector, wrong password, altered ciphertext, duplicate account and database reopen tests. |
| WebView and IPC | Dismissing the preview left a valid backend token until timeout. Edit, cancel, blur, timeout and unmount now request revocation of that exact token. A focused main window and a separate native prompt with No selected are required before signing. | Mocked cancellation, token scope, native prompt text, exact units, timeout and changed review tests. Revocation is best effort. Once a native prompt is open, decline there. |
| Data isolation | The debug server previously used the installed profile. Debug builds now use a separate development folder with a shared process lock. CSP blocks form destinations and base URL changes. | Build checks and configuration review. Debug builds start with separate settings and history. No migration of installed data. |
| Signing and RPC | Checked runtime identity, metadata, recipient, integer arithmetic, reserve, nonce, local signature verification and one-attempt broadcast. Added explicit chain binding and WebSocket frame and message limits. | Wrong network, changed balance, fee, nonce, amount and recipient, offline payload vector and public test transfer. |
| Recovery from interruptions | A durable receipt precedes broadcast. An unresolved sender cannot submit again. Database connections disable trusted schema and request FULL synchronization. | Simulated lost response, duplicate rejection, mismatched finality data, success and failure cases. Reopened the test database before finalization. |

## Testnet 2 evidence

The opt-in [test](../src-tauri/src/transfer/testnet.rs) used the [public test network](https://mf.life/developers/testnet2/) and two newly generated accounts in a temporary encrypted database. It checked genesis, runtime 127 and pinned metadata before requesting faucet funds. Only the test build includes this path. The harness called the backend directly without the desktop password form or native approval dialog. No owner account was loaded.

| Measurement | Test MFC |
| --- | ---: |
| Initial faucet balance | 10 |
| Amount received | 0.01 |
| Estimated fee | 0.00147759936 |
| Actual fee from balance difference | 0.00147759936 |
| Sender after finality | 9.98852240064 |

[Finalized block 259611](https://mf.life/api/explorer/blocks/259611), extrinsic index 1, success true. Transaction hash `0xe51ff0eae6a6616b3b81174ad0b5a2f8a77f9c8de2a4a7b9d976fd2396a4b672`.

The Explorer initially returned HTTP 404. Status reconciliation retried the lookup without resending. The run finished in 112.89 seconds including funding and finality. The fixture removed its temporary database. The live run preceded the final SQLite, WebSocket and consent changes. Subsequent checks used offline fixtures and public read-only queries.

## Dependency review and remaining risk

- npm audit reported zero known vulnerabilities. Updated bundled SQLite through rusqlite 0.41.0 and libsqlite3-sys 0.39.1 for [RUSTSEC-2026-0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html).
- cargo-audit 0.23.0 still reports [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) on curve25519-dalek 4.1.4 through schnorrkel 0.11.5. The locked crate gates the AVX-512 path on nightly in src/backend/mod.rs. The checked compiler was stable rustc 1.101.0. Keep stable builds and review again when updating the signing stack. No advisory was suppressed.
- A compromised OS or WebView can expose entered secrets. IPC strings and clipboard data cannot be reliably wiped. Public receipts and addresses are readable locally. A malicious local writer can disrupt status tracking. Network results rely on the RPC and Explorer operated by the same provider. A fee estimate is not a hard cap.
- Edge tests use mocked IPC. The initial review did not include a Mainnet transfer, third-party audit, installer verification or host compromise testing.

## Follow-up Windows desktop check

The owner reported completing a Mainnet transfer in the Windows 0.5.0 preview built from the code in 25c92da. Read-only verification matched the hash of the encoded extrinsic in a finalized RPC block to the Explorer block hash, index, execution result and transfer event. The recipient and amount matched the receipt. The quoted and paid fees matched the withdrawal event. The local receipt was finalized with no pending flag. No second submission was needed.

This check verifies a successful payment. The native dialog interaction was performed privately by the owner. Its visual layout and default rejection behavior were not independently observed. Recheck cancellation and expiry with isolated fixtures. Keep personal transaction identifiers out of the repository.
