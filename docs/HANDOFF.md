# MyMFC development handoff

Checkpoint: 0.8.0-dev.3, branch `dev`, code through `a283acc`. This is a snapshot. Check the current branch, commits and working tree before resuming. Follow [AGENTS.md](../AGENTS.md) and the owner's current instructions. Earlier test and publication permissions were task-specific.

## Resume from a clean machine

Clone `https://github.com/Fraille/MyMFC.git` with `git clone --branch dev https://github.com/Fraille/MyMFC.git`. In an existing checkout inspect local work before switching branches. Fetch origin and fast-forward only when safe. Keep unrelated work intact. Use the actual checkout path.

- Windows 11 x64: run `.\scripts\setup-windows.ps1 -CheckOnly` in PowerShell. See [README](../README.md) for prerequisites. Keep the current installed EXE and profile untouched. The mocked desktop suite uses Edge.
- Ubuntu amd64: follow [LINUX.md](LINUX.md) for build dependencies and the isolated WebKitGTK smoke test. Prefer a native Linux filesystem in WSL. No previous WSL home, build cache or system packages are assumed.
- From the repository root run `npm ci`, `npm run lint`, `npm test`, `npm run build` and `node scripts/check-platforms.mjs`. In `src-tauri` run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`. See [TESTING.md](TESTING.md). On Windows run `npm run test:ui` from the root. Platform dependency checks do not compile every target.
- Git contains source and lockfiles. Rebuild artifacts locally. Do not transfer personal wallet data, recovery phrases, signing keys, node databases, local shortcuts or credentials. Keep downloaded components and generated packages out of commits. The optional package script writes a deb in its working directory.
- Do not use the installed app for smoke tests. With Linux mining components installed, the app can poll NVIDIA hardware on startup. Use a clean environment without them for offline UI checks. Do not start the node, CUDA helper, mining or hardware tests without specific permission. No real keys or payments in tests. The owner enters secrets and approves any real transaction.

## Product and architecture

- Discuss work in Russian. Keep UI, code and docs in English. Preserve the matte near-black Fraille design, white text, #2FE0E8 accents, restrained dividers and rare Press Start 2P accents. Keep local mining and network stats separate. Use grouped left navigation, right controls, one dashboard with block markers, block activity and recent sessions. Wallet retains My wallet, Contacts and Manage. No fake account when empty.
- Tauri 2, React, strict TypeScript, Rust and SQLite. Preserve Windows behavior including recovery, weekly schedules, Multi-GPU, analytics, wallet, notifications, tray, installer and signed updater. Tauri update signatures and Windows Authenticode are separate. Use pre-releases only when publication is requested.
- Read [ARCHITECTURE.md](ARCHITECTURE.md), [CONCURRENCY.md](CONCURRENCY.md), [SECURITY.md](SECURITY.md), [WALLET-AUDIT.md](WALLET-AUDIT.md), [PORTABILITY.md](PORTABILITY.md) and [ROADMAP.md](ROADMAP.md) as needed. Older milestone notes describe historical states. Check current source and tests.
- `982c2ad` isolated platform code. `e08dbc5` added Ubuntu packaging and watch-only support. `dd7b5b3` added encrypted local wallets, phrase import, .mymfc backup/restore and native GTK confirmation with Cancel as default. Linux has no screen capture exclusion. An intermittent GTK file-chooser warning occurred in earlier Xvfb runs. Restore succeeded. No Linux Mainnet payment was tested.
- `a283acc` connected Ubuntu to the shared mining supervisor. See `src-tauri/src/{main,mining,smart,schedule,recovery}.rs`, `platform/unix.rs`, `platform/unix/mining.rs`, `platform/nvidia.rs`, and `src/main.tsx`. Keep the Linux IPC allowlist narrow. Windows retains its own job control, helper paths and hashes. The optional amd64 component package uses upstream 1.10.2, a distinct chain-spec hash and root-owned files. Keep `scripts/build-linux-components.sh` and Linux runtime pins in sync.
- Ubuntu artifacts at this checkpoint were MyMFC_0.8.0-dev.3_amd64.deb and mymfc-mining_1.10.2-1_amd64.deb. These unsigned local builds were not published as a release.

## Evidence and next steps

At this checkpoint 68 Windows and 65 Linux Rust tests passed, plus 8 frontend tests, Clippy and mocked UI checks including CPU, GPU and Hybrid selection. Ubuntu 26.04.1 under WSL2 used Xvfb and software rendering. Native navigation and disposable wallet backup/restore passed. Package checks covered hashes, payload and simulated installation. Shutdown tests used sleep processes. These checks do not establish live mining, GPU performance or native desktop compatibility.

1. Reproduce available offline checks. First extend Linux fixture coverage for missing or modified components, CPU-only hosts, stale GPU sensors, Hybrid worker failures and cleanup on quit. Preserve manual start and fail-closed gates. Avoid duplicate tests by inspecting existing coverage.
2. On a disposable native Ubuntu desktop verify package install, upgrade, removal and profile retention. Check Wayland and X11. With separate authorization for each hardware test, check sync and restart persistence, CPU, NVIDIA CUDA and Hybrid, temperature protection, rates and graceful and emergency shutdown. Confirm no worker remains. Do not assume WSL reproduces native NVIDIA paths or telemetry.
3. If hardware is unavailable, continue offline with Linux Smart Mining, tray and desktop notification adapters. Detect actual capabilities. Never treat unknown idle time as permission to increase load. Hide to tray only with a reliable reopen path. Preserve per-event preferences and amount privacy. Test unavailable services with fixtures. Keep Windows regressions in scope.
4. After Linux acceptance, plan 0.9.0 macOS Apple Silicon. Verify native builds, wallet security and dialogs, packaging and available compute backends separately. No CUDA assumption. Independent wallet security review remains open.

Record tests actually run, limitations and commit IDs at each handoff. Avoid broad redesigns, localization or speculative performance work.

## Apple Silicon follow-up on dev, based on 531333f

The working tree adds Unix component fixtures, CPU without sensors, the eight-second GPU freshness boundary, Hybrid failure classification, quit escalation and a Linux pidfd drop test. The supervisor rechecks sensors before launching each CUDA worker and checks workers and sensors again after blocking calls before adjusting gates. Smart Mining now uses the Linux Mutter adapter with an active-use fallback. No changes to wallet storage, component pins or manual start.

On macOS arm64 with Rust 1.101.0 and Node 24.13.0, npm ci, lint, 8 frontend tests, build, mocked Chrome UI, platform graphs, rustfmt, locked Clippy with warnings denied and 67 Rust tests passed. Three opt-in tests stayed ignored. A temporary x86_64-unknown-linux-gnu check covered the component, NVIDIA, process and idle modules and their tests without native linking. This was not a Linux app build.

Next run the locked suite on Ubuntu amd64, including pidfd tests. Check Mutter availability and fallback on GNOME Wayland and X11, then package lifecycle, tray and alerts. Native Linux and Windows checks were not repeated on this Mac. No node, CUDA, mining, hardware tests, payments or release actions.

## Desktop integration follow-up on dev, based on 531333f

The working tree now includes Linux tray and desktop notifications. See the [Ubuntu checklist](LINUX.md#native-desktop-checklist). The owner will run native Linux checks. The tray requires the Ayatana runtime and a registered item on a live desktop host. Check hiding, menu actions, host loss and restoration, then notification delivery and preferences on Wayland and X11. Keep the optional mining package absent during desktop-only verification.

On Apple Silicon, 71 Rust tests passed with three opt-in tests skipped. Eight frontend tests, lint, typecheck, Vite build, mocked Chrome UI including Linux service loss and recovery, rustfmt, platform graphs and locked Clippy passed. Clippy also checked all targets for x86_64-unknown-linux-gnu and x86_64-pc-windows-msvc from macOS. Cross-checks used external SQLite discovery, Linux GTK documentation mode and cross-platform headers without linking the apps. No Linux or Windows executable, desktop service or deb was tested in this follow-up. The source version remains 0.8.0-dev.3. No node, mining, hardware test, real transfer or publication.

## macOS preview on dev, based on fb75187

The [macOS build guide](MACOS.md) covers the isolated 0.9.0-dev.1 Apple Silicon preview. Native smoke checks covered launch, public network data, adding a disposable watch address, balance, Receive QR, privacy masking and removing the address. The app returned to an empty profile. The ad hoc signature passed strict verification.

Lint, eight frontend tests, mocked UI checks, platform dependency checks, rustfmt, Clippy and 72 Rust tests passed. Three opt-in tests stayed ignored. Windows and Linux were not run natively. No node, mining, hardware tests, private keys, transactions or publication. Next verify native file dialogs and encrypted backup recovery with disposable accounts before enabling local wallet operations.

## macOS local wallets · 0.9.0-dev.2

The preview now uses the same encrypted accounts, backup format, isolated wallet worker and transfer pipeline as Windows and Linux. The macOS command list still excludes mining, tray preferences, alerts and updates. AppKit handles file selection and final payment consent. Return is bound to Cancel. See [macOS checks](MACOS.md).

The local arm64 bundle passed strict signature verification and the offline worker suite. The native Open panel opened and cancelled cleanly on an empty profile. Rust reported 74 passed and three ignored. Eight frontend tests, lint, typecheck, the expanded mocked UI suite, Clippy, rustfmt and platform graphs passed. The native Save panel and payment dialog still need manual acceptance with disposable fixtures. No live payment, mining, hardware tests, native Windows or Linux runs, notarization or publication.

## macOS menu bar and notifications · 0.9.0-dev.3

The [macOS checklist](MACOS.md#menu-bar-and-notification-center) covers the bundled app. The macOS menu uses Tauri and the native notification bridge uses UserNotifications. A dedicated command persists only the close preference. macOS retains Dock minimization and can reopen a hidden window. The shared alert worker is enabled with opt-in wallet categories. Mining remains disabled.

The local Apple Silicon build passed signature verification and the offline wallet smoke test. Native checks covered launch, default alert controls, staying open after closing the window, quitting, restarting and restoring the original close preference. Rust reported 76 passed and three ignored. Eight frontend tests, expanded UI fixtures, lint, typecheck, Clippy and dependency graphs passed. Windows and Linux were not run natively. No live keys, transfers, mining, hardware tests or publication.

## Apple Silicon CPU preview · 0.9.0-dev.4

Based on 007a945. The original CPU build command scripts/build-macos-cpu.sh now forwards to the [current build](MACOS.md#apple-silicon-cpu-and-metal-mining). The script checks the upstream DMG, node, Mainnet spec and licenses. The ARM64 bundle uses upstream mfc-node 0.2.2, a private process group and a pipe guardian. Rust rejects non-CPU modes. The app starts idle, with one CPU thread by default. The Windows and Ubuntu component pins remain unchanged.

Verified app signature, packaged hashes, native Settings and Mining setup, Idle / Stopped after restart, and Command-Q while idle. The final build passed the offline wallet smoke test, 78 Rust tests with three ignored, eight frontend tests, mocked UI, lint, typecheck, rustfmt, Clippy and platform dependency graphs. A temporary Linux compile check covered the shared stop logic, component verification, NVIDIA parsing and process tests without linking GTK. No native Windows or Ubuntu regression run. Only harmless sleep processes exercised shutdown and pipe loss. No node, mining, hardware tests or payments were run. Check free disk space and obtain separate authorization before live validation. Native sync, CPU rate and shutdown under load remain unverified.

## Apple Silicon Metal preview · 0.9.0-dev.5

Use [the mining build script](MACOS.md#apple-silicon-cpu-and-metal-mining) for the ARM64 bundle. The node and MFCMetalMiner come from the same MFC Miner v1.9.4 disk image. The Metal worker receives a loopback port and an absolute control file path. CPU mining threads are disabled in Metal mode. The app remembers the selected mode and starts idle. Missing, stale or excessive GPU temperatures block mining. AppleSMC sensor support varies by model. Hybrid and Smart Mining remain unavailable on macOS.

On Apple Silicon, 83 Rust tests passed with three ignored. Eight frontend tests, mocked UI, strict TypeScript, ESLint, rustfmt, Clippy, platform graphs, release packaging, code signature, component checksums and the isolated wallet check passed. Native Settings showed Verified for Node 0.2.2 + Metal and Mining setup showed CPU, Idle and Stopped. The two macOS-Metal screenshots under src-tauri/target/parity/screens use synthetic readings. Isolated Rust compile checks covered Windows and Linux process handling, components, NVIDIA parsing, worker status and shutdown. Full native Windows and Ubuntu checks remain pending. No physical sensor check, node or miner execution, live transfer or publication. Confirm available storage before any separately authorized live sync.

## Apple Silicon Hybrid and Smart Mining · 0.9.1-dev.1

The macOS overlay adds Hybrid with separate CPU and Metal gates. Optional Smart Mining uses a bounded Quartz idle-time query and the shared GPU controller. It never changes CPU thread count. Unknown activity keeps the active-use limit. See [macOS setup](MACOS.md) and [concurrency notes](CONCURRENCY.md#apple-silicon-hybrid-preview).

85 Rust tests passed with three ignored. Eight frontend tests, mocked UI, platform dependency checks, lint, strict TypeScript, rustfmt, Clippy, ARM64 app packaging, signature, component verification and isolated wallet smoke checks passed. macOS-Hybrid-hardware.png contains synthetic readings only. Physical sensors, Quartz activity changes, live node sync, concurrent mining, sustained temperatures and throughput remain unverified. No native Windows or Ubuntu regression run. No automatic mining or new helper pins.

## Unix hardware monitoring · 0.9.1-dev.2

Linux development builds read a single accessible package-0 powercap counter. macOS uses optional I/O Registry device statistics for utilization and unified memory. The energy meter uses the undocumented IOReport interface for estimates in Analytics. Unknown units, absent counters and resets leave gaps. The packaged components and Windows EMI implementation are unchanged.

88 Rust tests passed with three ignored. Eight frontend tests, mocked UI, strict TypeScript, lint, rustfmt, Clippy, platform dependency checks, an isolated Linux energy module compile, ARM64 packaging, signatures, component hashes and isolated wallet checks passed. No native Linux or Windows regression run. Hardware support and IOReport compatibility remain unverified. No node, miners, sensor tests or payments were run. Check disk space before building or syncing. The local debug cache was cleared after testing to recover space.

## Linux and macOS background controls · 0.9.1-dev.3

Both Unix builds share the status menu, explicit hide and restore, log navigation, manual start, normal and emergency stop, and controlled quit. The dedicated save_tray command updates only the background preference during a session. Linux retains registration monitoring and window recovery. AppKit reports main-window minimization on macOS. Windows retains its existing tray gestures and version.

On Apple Silicon, 89 Rust tests passed and three were ignored. Eight frontend tests, mocked UI, strict TypeScript, lint, rustfmt, Clippy, dependency checks, ARM64 packaging, signature and component verification and the isolated wallet worker passed. Native desktop interactions and Windows and Linux builds remain unverified. No node, mining or hardware tests ran.

## Signed Ubuntu and Apple Silicon updates · 0.9.1-dev.4

Unix Settings now share Stable and Preview channels, optional startup checks, notifications, and opt-in download with Windows. Discovery requires a matching package and detached signature. The Unix verifier checks the project key, signed filename, version and package bytes before offering a native, default-cancel handoff. The OS completes the upgrade. Windows keeps its existing updater, NSIS and latest.json. See [signing steps](TESTING.md#unix-update-packages).

On Apple Silicon 93 Rust tests passed, three were ignored, and eight frontend tests passed. Mocked desktop checks covered signature failure, cancellation, channel switching and startup download without installation. Lint, type checking, formatting, Clippy and target dependency checks passed. Test the Windows signing script on the signing account and exercise native package handoff using isolated profiles before distribution. The first updater-enabled Unix build needs manual installation.

## Wallet security · 0.9.1-dev.5

Ubuntu and Apple Silicon now cover the wallet and details panel on focus loss and reset the account view, with native prompt handling. Screen capture of visible content remains possible. Unix SQLite access checks ownership, file types, links and permissions. Transfer review tokens remain revocable after the native prompt opens. Backup selections expire on epoch changes and restore rechecks authorization before committing. The Ubuntu Xvfb harness now includes focus transitions and legacy permission checks. Windows retains its existing capture policy and database access.

On Apple Silicon 97 offline Rust tests passed and three opt-in tests were skipped. Eight frontend tests, mocked UI, strict TypeScript, lint, rustfmt, Clippy and platform checks passed. The ARM64 bundle passed local signature and component checks. The dev.4 and dev.5 workers each restored the other's synthetic backup in memory. Native desktop focus behavior, Linux and Windows builds and cross-OS backup exchange remain to be verified. No node, mining or real transfers were used.

## Desktop builds · 0.9.2-dev.1

The desktop workflow replaces the Ubuntu-only opt-in job. Pushes to dev build the three native installers with separate job results, per-file checksums and 30-day artifacts. Release signing and publication stay separate. The Windows setup, application, tray, Ubuntu desktop and macOS bundle use the supplied artwork. Keep the source PNGs with the generated desktop icons. See [desktop checks](TESTING.md#desktop-builds-and-icons).

## Wallet preferences · 0.9.2-dev.2

Local passwords now accept 8 to 256 characters. Backup passwords still require at least 12. Lock wallet on minimize is opt-in and also applies to app switches on Linux and macOS. The five-minute timeout and independent transfer approval remain in place. Sign all three packages with the existing updater identity before publishing the preview.
