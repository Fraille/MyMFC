# Linux and macOS compatibility audit

Baseline is the Windows 0.7.0-dev.4 preview. The first targets are Linux x86-64 (GNU) and macOS arm64. Windows x64 and the [Linux wallet preview](LINUX.md) have automated desktop checks. Keep development profiles disposable on both new targets.

## What stays shared

React views and Tauri command names, Mainnet validation, QR generation, fee and receipt logic, encrypted backup format, worker protocol, SQLite migrations, charts, scheduling rules and the session state machine stay in the same source tree. No profile migration, wallet conversion or new component pins are required for this refactor. Cross-OS behavior still needs native verification.

## Boundaries and remaining work

| Area | Current behavior | Before enabling on Linux and macOS |
| --- | --- | --- |
| Rust and WebView | Cargo selects the Windows bindings and updater plugin only for Windows. Linux resolves GTK, WebKitGTK and AppIndicator. macOS resolves AppKit and WebKit. | Run locked native builds. Check WebKit IPC, clipboard, CSP, fonts, scaling and QR rendering. The mocked UI suite uses Edge. The native Ubuntu suite uses WebKitGTK. |
| Data and locking | Tauri resolves app-local data. SQLite and the instance file lock are shared. | Test private profile directories, database and WAL permissions, duplicate launch, debug profile separation, interrupted writes and non-ASCII paths. Use synthetic accounts only. |
| Wallet | Windows dialogs, default-No approval and capture policy live in platform/windows/dialogs.rs. Linux uses parented GTK prompts with Cancel as default and local backup choosers. Ubuntu and macOS cover the wallet on focus loss and restrict SQLite files. Screen capture remains possible. The [macOS preview](MACOS.md) uses the shared local wallet and AppKit file and payment dialogs. | Validate native parented dialogs, focus, cancellation, stale reviews, protection policy and worker isolation on each OS. Test encrypted restore in both directions with disposable profiles. Use offline payment fixtures only. |
| Backups and clock | Shared validation and readback. Exclusive creation on Windows, create-new with mode 0600 on Unix. GetLocalTime and localtime_r supply Sunday-based local days. | Check time-zone changes, DST and weekly overrides. Test no overwrite, permissions and file-picker cancellation on real filesystems. |
| Mining | Windows retains pinned binaries, read locks, suspended launch inside a kill-on-close Job and console shutdown. Linux verifies pinned system files and uses pidfds and a parent death signal. The optional ARM64 bundle uses verified CPU and Metal components and a private process group with a pipe guardian. | Establish trusted binaries and per-target hashes, verify gate and RPC compatibility, and prove descendant cleanup on quit, crash and restart. Start with fixture processes, then separately authorized native tests. |
| GPU and energy | Windows and Linux share the NVIDIA CSV parser. Linux can query GNOME Mutter for idle time. Windows uses EMI. Linux can read single-package RAPL. macOS uses MFCMetalMiner, read-only AppleSMC GPU temperatures, optional I/O Registry statistics and experimental IOReport energy estimates. | Validate Linux driver paths, access and sensor loss on native Ubuntu. Validate Metal and temperature coverage on each Apple Silicon family. Check Hybrid shutdown and Quartz idle detection on macOS. Multi-GPU remains disabled. |
| Tray and notifications | Shared Tauri menu, Windows WinRT delivery and Linux AppIndicator with freedesktop notifications. The macOS bundle uses a Tauri menu bar item and UserNotifications. | Test tray availability, hide and reopen, single-instance focus, privacy and permission denial. Avoid hiding the only window without a reliable reopen path. |
| Distribution | Windows uses NSIS. Ubuntu uses a dedicated deb config and a generated Linux dependency list. Linux and macOS verify detached Tauri signatures and hand off deb or dmg files after native confirmation. Windows signature, asset, registry and restart checks remain intact. | Separate target packaging, license inventories and signed update assets. Test wrong-target rejection, rollback and profile retention. Validate macOS signing and notarization. |

## Verification and sequence

Run `node scripts/check-platforms.mjs` at the repository root. This resolves the locked runtime dependency graphs for all three targets and scans shared Rust files for common Windows APIs. Host proc macros are excluded because they execute on the build computer. This check does not compile the target or exercise a native desktop.

1. On each native host install the desktop toolchain and WebView dependencies. Run `npm ci`, `npm run build`, then `cargo check --locked --all-targets` and `cargo test --locked` from src-tauri. Keep ignored tests opt-in. Start with Linux, then Apple Silicon.
2. Use a disposable profile for an unbundled desktop smoke test. Validate network views and analytics first. Replace Windows-only copy and unsupported controls in Devices, Wallet, Send, Notifications, Smart Mining, Settings and Updates with verified capability information.
3. Exercise platform dialogs and cleanup before enabling wallet or mining. Test applications and packages separately. Verify the generated macOS license inventory before distribution. Never reuse the Windows setup manifest on another OS.
