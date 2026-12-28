# Roadmap

## Planned milestones toward 1.0

| Target | Scope |
| --- | --- |
| 0.6.0 | Address book, maximum spendable amount, transaction filters and notifications. English interface |
| 0.7.0 | Signed updates, installers, independent security review and user documentation |
| 0.8.0 | Linux preview, starting with x86-64 |
| 0.9.0 | macOS preview, starting with Apple Silicon |
| 1.0.0 | Stable release after public testing with a published platform and hardware support matrix |

### Linux and macOS ports

Start platform separation during 0.5.1. Keep the wallet format, transaction checks, analytics and UI shared. Isolate process supervision, native payment confirmation, file pickers, local time, sensors and energy metering behind platform interfaces. Preserve Windows behavior and fail closed if native approval is unavailable.

For each port, verify node and miner availability, provenance and packaging before enabling mining. Test the wallet and analytics first, then CPU mining. Evaluate NVIDIA CUDA on Linux and a Metal backend on macOS separately. Enable GPU, Hybrid and multi-GPU modes only on verified configurations.

Test native installation, upgrades, backups restored across all three systems with disposable accounts, payment cancellation, scheduling, emergency stop and worker cleanup. Plan signed Linux packages and a signed, notarized macOS build. Publish limitations with each preview.

## 0.6.0 · Wallet tools

In development. Local Mainnet contacts with search, rename, removal and transfer prefilling are available. MAX uses integer base units, estimates fees at a pinned block and leaves the account reserve. Recent activity supports combined direction and status filters. Windows notifications are available for incoming MFC, transfer outcomes, local block finds, abnormal session stops and lost node connectivity. Each category is opt-in and amounts are hidden by default.

## 0.5.1 · Wallet Security & Trust

In development. My wallet groups send, receive and activity. Manage groups address selection, local names, account creation, recovery and security. The side panel keeps mining controls within reach. Local password changes check the replacement before commit. Encrypted single-account backup, address preview and restore are available. The local view now locks automatically and Wallet requests Windows capture exclusion through a separate platform adapter. Local key operations run in a single-use worker process. Independent review and stronger OS sandboxing remain open.

## 0.5.0 · Wallet

Desktop preview. The watch-only milestone covers existing public Mainnet accounts, local receive QR codes, balances, recent native balance events and explicit payout selection. The local preview supports Sr25519 creation, full recovery phrase confirmation, encrypted storage and recovery. One public test vector matches the [official wallet](https://mf.life/wallet/) implementation. The native transfer preview includes runtime fee estimates, explicit confirmation, local signing, one submission attempt and persisted finality tracking. A [Testnet 2 backend transfer](WALLET-AUDIT.md) finalized using temporary accounts. A user-confirmed Windows desktop Mainnet transfer was verified against the chain and the local receipt. Automated tests do not use owner keys or real funds. Independent review remains outstanding.

## 0.4.0 · Advanced Analytics

Development closed after [offline acceptance](DEV-040.md) at 58df399. The Windows build and NSIS package passed offline checks. Hardware metering, installation and live Mainnet validation remain unverified. No release was published.

## Original milestones

| Phase | Current status | Remaining acceptance work |
| --- | --- | --- |
| 0. Environment and research | Windows tools and upstream manifests verified | Reproduce upstream binaries independently before wider distribution |
| 1. Architecture | Tauri, Rust, React, SQLite and locked builds | Keep security boundaries narrow |
| 2. Desktop UI | Redesigned five views, state-aware overview, local fonts, owner-supplied MyMFC logo and bracket tray icon | Verify native display changes and tray readability on multiple monitors |
| 3. Mainnet | Status, race, supply, charts, blocks, public account and matched payouts | Validate wider reward coverage and future runtime changes |
| 4. Native solo mining | Windows supervisor, RPC checks, verified helpers and load gate | Explicitly authorized live sync, start, load, stop and restart trial |
| 5. Hardware and history | NVIDIA sensors, safety stop, session summaries and SQLite | Verify under sustained authorized load and after an interrupted session |
| 6. Quality | Automated checks, live read-only APIs, Windows UI and GPU self-test | Full hardware lifecycle, extended offline recovery and external review |
| 7. Distribution | Unsigned per-user NSIS build | Test install, upgrade and removal on clean Windows. Review notices and signing before publication |

The MVP remains open until an authorized mining session verifies the entire lifecycle, hashrate, persistence and payout behavior.
