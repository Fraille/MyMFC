# Roadmap

## Planned milestones toward 1.0

| Target | Scope |
| --- | --- |
| 0.6.0 | Address book, maximum spendable amount, transaction filters and notifications. English interface |
| 0.7.0 | Full Windows installer, signed updates, independent security review and user documentation |
| 0.8.0 | Linux preview, starting with x86-64 |
| 0.9.0 | macOS preview, starting with Apple Silicon |
| 1.0.0 | Stable release after public testing with a published platform and hardware support matrix |

### Linux and macOS ports

The first [compatibility audit and platform split](PORTABILITY.md) follows Windows dev.4. The [Ubuntu preview](LINUX.md) has passed an extracted-package smoke test on WSL2. A clean desktop installation and macOS validation are pending. Keep the wallet format, transaction checks, analytics and UI shared. Isolate process supervision, native payment confirmation, file pickers, local time, sensors and energy metering behind platform interfaces. Preserve Windows behavior and fail closed if native approval is unavailable.

For each port, verify node and miner availability, provenance and packaging before enabling mining. Test the wallet and analytics first, then CPU mining. Evaluate NVIDIA CUDA on Linux and a Metal backend on macOS separately. Enable GPU, Hybrid and multi-GPU modes only on verified configurations.

Test native installation, upgrades, backups restored across all three systems with disposable accounts, payment cancellation, scheduling, emergency stop and worker cleanup. Plan signed Linux packages and a signed, notarized macOS build. Publish limitations with each preview.

## Windows polish before porting

- **0.7.1** · Show estimated synchronization time in Local node and progress in the tray. Include session rate, local blocks, hottest monitored GPU and combined GPU watts when available. Keep Dashboard as the first screen.
- Consolidate mining preferences in Mining setup, including the temperature limit, refresh interval and tray behavior. Keep Public balance on Dashboard. Wallet should start empty until a local or watch-only account is explicitly added.
- Add wallet balance masking, contact names alongside verifiable addresses, receipt hash copying and per-account backup reminders. Verify narrow layouts and Windows scaling at 100%, 125% and 150%.
- **Acceptance** · Use disposable profiles to check signed upgrades, clean installation, interrupted sessions, recovery and profile retention. Confirm native tray behavior and ETA with live data in a separately authorized session.
- **0.7.2** · Lower priority. Measure CPU, memory and request frequency while visible and minimized. Optimize only measured bottlenecks. Preserve safety monitoring and pending payment tracking. Repeat the measurements and run an extended stability check.

## 0.7.0 · Windows installation and updates

In development. The branded per-user Windows 11 x64 NSIS wizard supports installation, manual upgrades, optional mining downloads and profile-preserving removal. The first Windows pre-release is [v0.7.0-dev.1](https://github.com/Fraille/MyMFC/releases/tag/v0.7.0-dev.1). The dev.2 build introduces Tauri signature and version verification, optional background downloads and user-confirmed NSIS updates. A live two-release upgrade, clean VM acceptance and security review remain open. A user should be able to download one setup EXE from a GitHub pre-release and use MyMFC without the repository or development tools.

- **Setup wizard.** Use English copy, MyMFC branding and the Fraille publisher name. Show the version, install location and disk requirements. Offer a desktop shortcut and launch after setup. Create a Start menu entry and register MyMFC in Windows Installed apps.
- **First launch.** Check WebView2 and offer installation if missing. Explain download failures and allow retry. Keep the wallet usable without a GPU or mining components. Never start mining during installation or on first launch.
- **Upgrade and recovery.** Detect running instances, including the tray. Ask the user to finish active work before replacing files. Support upgrading from 0.6.0 and opening an existing development profile without duplicating the app or shortcuts. Preserve wallets, contacts, receipts, settings, history and synced node data. Verify signed updates before applying them and recover the working version if installation fails.
- **Uninstall.** Remove installed binaries, shortcuts and application registration. Keep user data by default and explain where it remains. Never delete wallet files or backups as part of routine uninstall.
- **Acceptance.** Test a clean Windows 11 VM with a standard user, missing WebView2, interrupted setup, invalid update signatures, upgrade, uninstall and reinstall. Use disposable profiles. Verify shortcut targets, wallet access, pending receipts, settings and node data after each applicable step. Document setup, recovery and signature verification alongside the independent security review.

## 0.6.0 · Wallet tools

Implemented on dev. Local Mainnet contacts with search, rename, removal and transfer prefilling are available. MAX uses integer base units, estimates fees at a pinned block and leaves the account reserve. Recent activity supports combined direction and status filters. Windows notifications are available for incoming MFC, transfer outcomes, local block finds, abnormal session stops and lost node connectivity. Each category is opt-in and amounts are hidden by default.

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
