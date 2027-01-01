# Testing

For the Linux preview, follow the [Ubuntu build and native UI checks](LINUX.md). The Windows test suite also exercises the Linux navigation and command restrictions with fixtures.

Run `node scripts/check-platforms.mjs` from the project root to check the three runtime dependency graphs and shared Rust sources. See [native acceptance steps](PORTABILITY.md).

## First launch and layout

On a fresh disposable profile, confirm that the welcome screen offers five section checkboxes without shortcut buttons. Check that Feedback opens https://fraille.com/feedback/mymfc in the default browser. Verify the empty selection cannot be saved. Hide Mining and Network overview, choose Blocks as the start page and restart. Check that only selected sections and Settings remain and that the welcome screen does not repeat. Restore all sections in Settings → Appearance. Use simulated mining to verify that emergency stop remains reachable. Check update startup acknowledgement while the welcome screen is visible.

On a fresh launch the mocked GitHub check should request a notification without downloading or installing. Disable the check, restart and verify the saved preference. Confirm existing Stable channel selections and explicit notification opt-outs survive an upgrade.

On each platform, upgrade a Preview profile to 1.0.0 or a later stable build. The first startup request must use Stable. Enable Preview manually, restart and upgrade again. Preview must remain selected. Repeat with startup checks disabled and confirm migration still runs without a request.

## Update acceptance for 0.9.3-dev.1

Exercise dev.10 → rc.2 → rc.10 → final for the same base version on disposable installations. Stable must skip both prerelease forms. Check unsigned notes, determinate and unknown-length downloads, failed verification, cancellation, pending transaction gates and profile retention. Check Windows NSIS downgrade refusal and Unix rollback after a failed startup. For macOS use the [one-time migration](MACOS.md#profile-migration) with synthetic accounts and verify persisted WebKit settings as well as both databases. Test a conflicting destination and interrupted migration. Do not use a live profile.

Deploy the RC-aware preview and downloads workflows to the default branch before offering RC packages through Pages. Test mirror selection before and after stable 1.0.0 without publishing a real stable release.

## ASERT upgrade checks

Use a disposable Windows profile with an old 1.10.2 helper placeholder to check the updater installs 1.10.4. Repeat without the placeholder to check wallet-only behavior. Confirm a bad digest blocks startup before spawning a helper. On Ubuntu simulate package replacement and verify root ownership. Keep both tests offline with respect to Mainnet. For macOS verify the bundled hashes and signatures without running helpers. The Rust fixtures exercise structured local block notifications. The chart fixture covers difficulty changes six seconds apart.

## Desktop builds and icons

The [desktop workflow](../.github/workflows/desktop.yml) runs on pushes to dev and supports manual dispatch. A newer push cancels the previous push build for that branch. The three jobs run independently. Each uses Node 24, locked npm dependencies, Rust 1.101.0 and locked Cargo dependencies. Run the following from the repository root to reproduce the common checks.

```sh
npm ci
node scripts/desktop-package.mjs --check-version
npm run lint
npm test
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

The source artwork is in `src-tauri/icons/source`. Run `npm run icons` with the locked Tauri CLI to regenerate the Windows ICO from the square PNG and the macOS ICNS and desktop PNG from the rounded image. The macOS job runs `npm run icons -- --check`. The tray uses the default window icon. The separate horizontal wordmark stays in the sidebar.

Windows checks the application and NSIS version resources. Ubuntu checks the architecture, version, payload, icon, dependencies and simulated installation. macOS checks the ARM64 app, bundled helpers, signature, icon and Applications link on a read-only mounted image. Each job exercises the isolated wallet worker and runs `node scripts/desktop-package.mjs` to check the installer name, format and size and report SHA-256. Ubuntu also uploads the optional mining DEB separately. No release is created and no application GUI or mining helper runs. Test real installation and upgrades separately on disposable profiles.

## Wallet security on Linux and macOS (0.9.1-dev.5)

Run `cargo test --locked` in src-tauri and `npm run test:ui` at the repository root. Offline tests cover database file permissions and links, backup file access, stale and consumed reviews, and focus loss while viewing a phrase or reviewing a transfer. Mocked dialogs exercise backup selection while the wallet is covered and check that a subsequent focus loss clears the password and selection. Rust tests simulate revocation before commit and verify rollback. The Ubuntu Xvfb harness switches focus to a second GTK window and checks that reopening corrects old database permissions.

For an offline compatibility check, supply two trusted executable paths on the same host to `node scripts/check-wallet-worker.mjs <new> <previous>`. Both workers must implement the v1 protocol. The test exports and restores a synthetic account in both directions and verifies the address and passwords in memory.

Use disposable profiles for native acceptance. Verify that a seven-character local password fails and eight characters work for creation, import, rotation and restore. Backup export still requires at least twelve. Minimize and restore an unlocked account within five minutes. Expect no password prompt by default. Enable Settings → Wallet security → Lock wallet on minimize, restart and repeat after unlocking. Expect a prompt. Disable minimize locking and verify that six minutes hidden leaves the view open by default. Enable inactivity locking for two minutes, hide for three minutes and verify that the view locks. Check that zero, fractional values and values above 1440 are rejected. Fully quit and reopen with startup protection off and on. Expect immediate viewing only when off. Confirm that Lock now, leaving Wallet, account switching and privacy mode still lock the view during a session. Confirm that sending still requires a password. Verify focus changes on GNOME Wayland, X11 and macOS, including the details panel, account lock, minimize, restore, system picker and Cancel. On Windows check the existing capture exclusion and fallback. Exchange a synthetic encrypted backup between clean test profiles on all three platforms, compare the full public address after restore and reject a wrong password. Keep real profiles, funds and mining out of the tests.

## Linux and macOS background controls (0.9.1-dev.3)

Run `npm run test:ui` with mocked IPC and `cargo test --locked` in src-tauri. Check the dedicated preference command during simulated mining, navigation to logs, stale GPU data, stop escalation and cancellation of pending recovery on quit.

On a disposable desktop with an empty profile and no mining components, verify default close, enabled minimize and close, explicit hide, restore, logs and Stop and quit. Check that Start mining is disabled without a payout address. Verify [Linux indicator loss and return](LINUX.md#tray-and-notifications) and [macOS Dock reopen](MACOS.md#menu-bar-and-notification-center). On macOS also check Command-Q while hidden with MyMFC active. On Windows check left-click restore, tooltip and right-click commands. Leave mining off throughout.

## Encrypted backup checks (0.5.1)

The Rust suite uses temporary SQLite stores and a synthetic 32-byte account. It checks source authentication, distinct passwords, fresh encryption, exclusive file creation, readback, tamper rejection, token isolation and expiry, address mismatch, rollback on an invalid inserted record, duplicate protection and unlock after reopening. The source database is removed before restore. Edge fixtures cover export, mismatch, wrong backup password, duplicate preview and restore through mocked IPC.

For manual Windows acceptance use an isolated empty test profile. Cancel both dialogs, save to a new path, try the same filename, check the backup against its original address and import on a separate empty profile. Confirm that mining payout is unchanged. Never delete a live account to test recovery.

## Unix update packages

Run `cargo test --locked updates::` in src-tauri and `npm run test:ui`. Offline fixtures check signatures, release channels, transaction gates, truncated frames, timeout, wrong-version startup, early exit, rollback failure and successful acknowledgement. The macOS tests exchange temporary directories without touching Applications.

On isolated desktops use two consecutive signed builds starting with dev.5, disposable profiles and no mining. Keep both release assets and signatures online. Check cancellation, unavailable rollback package, denied authorization, failed startup and a successful restart. Confirm the original process releases instance.lock before replacement and that the user profile survives. For the failure fixture withhold update_ready and verify recovery after 60 seconds. On Ubuntu verify the installed my-mfc version with dpkg-query and repeat with rollback authorization denied. On Apple Silicon verify automatic image detachment and recovery in a writable Applications directory. Test Windows NSIS separately.

Build the reviewed package on the target platform. Verify the embedded version, architecture, package contents and provenance there. Record its SHA-256 on the trusted build host before transfer. Starting with 0.9.2-dev.3, manually install the new build on every platform before testing subsequent updates. Earlier builds trust a different key. Never sign the old installers as the new bootstrap. On the signing Mac use the reviewed checkout and locked CLI. The signer reads the MyMFC item for com.fraille.mymfc.updater from the login Keychain. Use the independent lowercase SHA-256 values from the corresponding CI job summaries.

```sh
node scripts/sign-update-macos.mjs ./MyMFC_1.0.2-dev.1_amd64.deb "$UbuntuHash"
node scripts/sign-update-macos.mjs ./MyMFC_1.0.2-dev.1_aarch64.dmg "$MacHash"
node scripts/sign-update-macos.mjs ./MyMFC_1.0.2-dev.1_x64-setup.exe "$WindowsHash"
```

Publish each unchanged package and its adjacent .sig with the exact filenames under the corresponding GitHub pre-release tag, such as v1.0.2-dev.1. The CLI signs the filename and version. Unix clients do not consume latest.json. Keep the Windows setup and latest.json workflow below. Older Unix clients need a manual bootstrap. Test discovery from an earlier updater-enabled build against a newer signed pair.

## Windows update discovery (after 0.7.0 dev.1)

Run `cargo test --locked updates::tests` for version ordering and asset validation. The optional `cargo test --locked updates::tests::github -- --ignored --exact` reads the public release list without authentication. Edge fixtures simulate a newer preview and check the startup preference and release link. The version in Cargo.toml, package.json and tauri.conf.json must match the tag without its leading v.

The Mac signer verifies the package and signed filename and version against the embedded public key, then creates latest.json alongside the EXE. Publish the EXE, its .sig and latest.json together under the exact version tag. Never upload signing credentials. Maintain an independently encrypted offline recovery copy before wider distribution.

The installer fixture replaces the restart command with a marker and runs /S /UPDATE /R. Before promotion, install the bootstrap in a disposable Windows VM and test a subsequent signed release, cancellation, lock contention and restart. Do not test with real wallets.

## Windows setup (0.7.0)

After a trusted Tauri NSIS build, run `./scripts/test-installer.ps1 -Target src-tauri/target` from the repository root with PowerShell 7. Supply `-PreviousExe` with a trusted 0.6.0 or 0.7.0-dev.3 executable to test replacement of its actual bytes. The test recompiles the rendered wizard with a unique Windows identity, temporary profile and redirected shortcut folders, then checks silent install, shortcut targets, registration, lock refusal, downgrade refusal, rollback with a busy uninstaller, upgrade, uninstall and reinstall. The fixture uses a synthetic wallet marker and requires WebView2. No application or mining executable runs.

Before distribution, check the interactive wizard at 100% and 150% on a clean Windows 11 VM as a standard user. Test WebView2 installation, network interruption, optional component verification, setup cancellation and the start menu. Use disposable accounts for profile checks. Check that launch is optional, no mining starts and uninstall preserves the profile.

## Apple Silicon CPU and Metal integration

Follow [the macOS build guide](MACOS.md#apple-silicon-cpu-and-metal-mining). In a new CPU profile check Verify files for the bundled node, Metal helper and spec. The Rust suite uses synthetic temperatures and rates, mock load controls and harmless sleep processes. It checks pins, worker arguments, invalid modes, stale samples, overheating, lost sync, shutdown and pipe loss. The mocked UI covers manual payout, CPU threads, switching to Metal, changing load, missing sensors and returning to CPU without a start command. Hybrid fixtures check independent CPU and Metal loads, rate aggregation, sync loss and emergency shutdown. Quartz fixtures cover invalid and delayed readings. The UI switches from Metal to Hybrid, applies Silent and checks both workers. Native sensor checks, node launches, helper launches and live mining each require separate explicit authorization.

## macOS desktop integration

Follow the [native menu and alerts checklist](MACOS.md#menu-bar-and-notification-center) with the bundled app. Unit tests use an in-memory profile and a bare test executable to check fail-closed delivery, menu availability and persisted close behavior without prompting. UI fixtures simulate permission failure, acceptance, privacy and an unavailable menu.

## Linux desktop integration

The offline tests cover host and item matching, stale registration, restoration of hidden windows, nonzero notification IDs and the IPC allowlist. Linux-only tests construct D-Bus values without requesting a real notification. Browser fixtures simulate registration, loss, saved preferences, privacy, a failed notification test and recovery. For real panel and notification behavior use the [native desktop checklist](LINUX.md#native-desktop-checklist).

## Mainnet alerts

Run `cargo test --locked notifications::atom` in src-tauri for offline Atom filtering and revision tracking. To parse a saved official feed without contacting the network or showing desktop notifications, set MYMFC_ATOM_FIXTURE to the XML file and run `cargo test --locked notifications::atom::tests::local_snapshot -- --ignored --nocapture`. Verify the default enabled state, the official link and saved opt-out in the UI fixtures. Check that older profiles without the network field enable Mainnet alerts and retain other alert settings. On a disposable profile, confirm that failed requests preserve the last successful check with a stale warning.

## Windows notifications (0.6.0)

Offline Rust tests cover independent settings, SQLite persistence, masking, integer formatting, first observation, repeated polls, finality and loss of connectivity. Edge mocks cover all eight controls, persistence across navigation, privacy mode and Send test. To request a single native test toast with no account data, run `cargo test --locked notifications::tests::desktop_smoke -- --ignored --exact` from src-tauri. This registers the per-user MyMFC identity and checks Windows API acceptance. Check Notification Center separately for visibility.

## Contacts and MAX (0.6.0)

Rust fixtures exercise contact validation, duplicate refusal, rename and removal, insufficient funds, fee changes and SCALE width boundaries. Edge fixtures cover search, direct Send, manual selection, MAX, recipient changes and removal confirmation. The optional read-only public_fee test uses a synthetic budget for MAX with public addresses and dummy signatures.

## Wallet worker checks

Rust unit tests use the same serialization and dispatcher in memory, including the offline synthetic payment signature and database rollback checks. After building the EXE, run `node scripts/check-wallet-worker.mjs <absolute-path-to-mymfc.exe>` with a trusted new build. The script starts one child per operation with synthetic data. It checks generation, restore, rotation, verification, backup integrity, malformed and oversized messages, sender mismatch and a signature at a fictional checkpoint. No installed wallet or network access is needed. The smoke test does not drive Windows payment dialogs or broadcast.

## Wallet screen checks (0.5.1)

Edge fixtures cover capture-policy failure and retry, wrong passwords, manual lock, a simulated five-minute timeout, clock reversal, privacy changes, account switching, tray epoch changes and leaving Wallet. The native Windows flag was set and read back on a separate hidden test window. Manual desktop acceptance with an empty test profile should check actual capture tools, tray transitions and a running transfer review. Never use a funded account for these checks.

## Wallet management (0.5.1)

The offline Rust test password_change_is_atomic uses an isolated database and public fixture. It checks rejection of incorrect, repeated and short passwords, forces a corrupted replacement before readback, verifies rollback, and reopens the database after a successful change to check the old and new credentials. Edge tests exercise the Manage and My wallet screens, local nickname, password controls, sidebar switching, watch-only privacy, QR and transfers through mocked IPC. No real account is required.

## Native transfer checks

The [Testnet 2 check](WALLET-AUDIT.md) is excluded from normal runs. Only with explicit permission for one public faucet claim and one test transaction, run from src-tauri in PowerShell. It generates temporary accounts and cannot sign with an installed profile. Never repeat a claim to work around a faucet limit.

```powershell
$env:MYMFC_TESTNET2 = 'one-transfer'
try {
    cargo test --locked transfer::testnet::testnet_two_roundtrip -- --exact --ignored --nocapture
} finally {
    Remove-Item Env:MYMFC_TESTNET2
}
```

The offline suite checks decimal precision, reserve boundaries, changed reviews, SCALE signing payload compatibility with Polkadot.js 16.4.4, an encrypted public test vector with a fictional checkpoint, and a fake submission adapter that loses its response. It checks restart handling, duplicate suppression, execution status, UI cancellation and confirmation. The smallest-unit case checks the exact 12-decimal input, total debit, fee warning, edit and token revocation. The Rust tests also check the Windows confirmation text for a one-unit payment. No live transaction is submitted.

An optional read-only check from src-tauri is `cargo test --locked transfer::tests::public_fee -- --ignored`. It uses a public test vector and a dummy signature. Review the [reference wallet](https://github.com/PavelMuntyan/mfcoin-wallet/blob/aff52624c058b253e8c34e99dd812a8e51903e27/src/background/chain.ts) and runtime layout before changing any network pin.

## Local account checks

Use public test vectors only. The Sr25519 address vector uses the public BIP39 all-zero 128-bit entropy example. Its reference address was produced with @polkadot/keyring and @polkadot/util-crypto 13.5.5 and the official [MFCoin address encoder](https://github.com/PavelMuntyan/mfcoin-wallet/blob/aff52624c058b253e8c34e99dd812a8e51903e27/src/lib/mfc-address.js). The Rust suite checks invalid phrases, duplicate insertion, database reopen, wrong password and modified ciphertext. The browser fixture exercises creation, full phrase confirmation, password mismatch, password verification, restore preview and focus loss. Never save a screenshot of real recovery words.

## Watch-only wallet checks

Run the dev script with synthetic data. The Rust suite checks invalid addresses, duplicate watch entries, removal, payout isolation, account identity, balance overflow and event direction. tests/wallet-qr.txt is the QR matrix for the public address vector in network.rs. Never send funds to a fixture address. The UI suite checks privacy, a disabled payout change during mining and an explicit confirmation while idle. No hardware, live account or transaction is required.

## Unix monitoring fixtures

Rust tests use a temporary powercap directory and synthetic cumulative energy values. They cover missing files, package filtering, ambiguous systems, unit conversion, resets, invalid values and long gaps. Test builds do not open actual meters. The macOS GPU fixture separates utilization and unified memory from temperature availability. The UI fixture checks 37% measured utilization and 1.50 GiB of GPU memory at 25% configured workload. A native check of IOReport channels, registry properties or readable powercap domains requires specific approval.

## Advanced Analytics development checks

Use the offline checks below. The synthetic EMI test covers package channel selection, truncated metadata, counter resets and long intervals. The SQLite test checks window boundaries, missing energy and component totals. The UI fixture uses 30 W CPU and 110 W GPU over 600 seconds. Expect 140 W and a rounded cost of 0.006 at 0.25 per kWh. Check missing readings in CPU mode and the probability view. Check the CPU fixture for 0.003 expected blocks and a 30-day CPU export request. SQLite fixtures check interrupted samples, boundary finds, filtering, missing values and repeated CSV creation in a temporary folder. The energy series tests check unequal durations, filters, missing intervals and unit conversion. Network fixtures exercise duplicate UTC timestamps, out-of-order readings, missing data and 7/30/90-day selectors. The UI suite checks chart switching, hover details and narrow layouts. These fixtures do not validate physical meters or live Explorer data.

## Development checkpoints

See [the 0.4.0 plan](DEV-040.md). Run `./scripts/verify-dev.ps1` on dev for the offline suite or add `-Package` to also build the isolated Windows binaries. The compatibility fixture removes the 0.4.0 schema additions from a temporary database before reopening it twice. It never opens the installed history.

## Commands

From an x64 PowerShell session with Cargo on PATH, run the following.

```powershell
.\scripts\setup-windows.ps1 -CheckOnly
npm run lint
npm test
npm run build
Push-Location src-tauri
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
# Optional read-only live check using a public Mainnet account, no local mining
cargo test public_api -- --ignored
Pop-Location
npm run tauri build
```

The offline suite covers state, loss of sync, fake process failure and shutdown, log parsing, address validation, amount precision, payout matching, migrations, settings, missing helpers, unavailable sensors, backoff and a local HTTP 503. Windows job tests run whoami and a loopback ping. Kill-on-close is verified by child lifetime because Windows may return zero on forced termination.

## Session record

- Windows 11 Pro x64 build 26200, PowerShell 7.7, Git 2.56, Node 26.13.1 LTS, npm 11.20, Rustup 1.29.3, Rust/Cargo 1.101, MSVC 14.52.37025, Windows SDK 10.0.26100.0 and WebView2 159.0.4402.78.
- TypeScript strict, ESLint, frontend build, 3 Vitest and 14 local Rust tests, rustfmt and Clippy passed. The separately run public API test passed, including 7/30/90-day responses and a historical payout pair. A slow analytics request initially timed out at eight seconds. Analytics now allow thirty seconds.
- Built the optimized EXE and unsigned per-user NSIS installer. Opened the desktop application and inspected Overview, Mining, Network, History and Settings. Checked the default view and 125% WebView2 rendering without changing Windows display settings. Actual Windows DPI transitions, multi-monitor movement and clean installation remain untested.
- RTX 4060 Ti, driver 617.14. Live nvidia-smi sensors worked. The owner authorized only MFCCudaMiner.exe --validate-only. The hash-pinned helper returned 8/8 matches and exited with code zero. No node, benchmark or mining session was started.

## Dev UI regression testing

Run `npm run test:ui` with Microsoft Edge on Windows or Google Chrome on macOS. The script builds the frontend, serves it on loopback and injects a test-only IPC replacement into a headless browser. All screenshot values are fixtures. No native application is launched. The test fails on unhandled browser errors, unexpected control commands or horizontal overflow of the main panels.

The suite visits five pages and all seven supervisor phases. It checks the available CSS viewport at 100%, 125% and 150% equivalents of 1216×814, 1366×768, 1920×1080 and 2560×1440. This does not change Windows settings or test native monitor DPI transitions. Review the captures in `src-tauri/target/parity/screens`.

The dev redesign passed 6 Vitest tests, 14 offline Rust tests, strict TypeScript, ESLint, rustfmt, release Clippy and the headless UI suite. Live RPC and hardware tests are excluded from this redesign pass.

## Parity build checks

Use the standard src-tauri/target directory for Windows builds. After npm run tauri build, run .\scripts\checksums.ps1 in the same shell. Both unsigned outputs are listed relative to the release directory in SHA256SUMS.txt.

20 offline Rust tests passed in release mode plus a separate read-only public API test using a published account. These include CPU and CUDA gate values, local day and night boundaries, old settings compatibility, isolated SQLite, worker lifetime, payout arguments, imported block exclusion, stale rates and tray control states. The live node from the earlier build was left running. Read-only inspection found only loopback TCP listeners and matching SHA-256 for all three components.

6 Vitest tests and the headless IPC suite passed. The suite now also opens the console via simulated tray request, rejects equal start times, saves a night load, switches to CPU and checks readiness without GPU sensors. No hardware session or native application was started. Native tray behavior, clipboard, actual worker throughput, restart and clean install remain acceptance checks.

## Concept 07

Run npm run test:ui for offline Edge checks against mocked IPC. These cover all ten pages, eight engine phases, scaled layouts, both sidebar toggles, privacy, exact balance, chart markers, tray navigation, scheduling and CPU/GPU selection. The Rust storage test covers sensor averages and address payout matching. These checks do not start mining or establish live block attribution.

## 0.2.0 recovery checks

Offline Rust tests exercise the retry cap, cancellation during countdown, fatal errors, stall timers, simulated worker loss, peer loss, zero hashrate, fresh verification after reconnect and reopening an interrupted SQLite session. The UI suite uses mocked IPC for the recovery countdown, cancellation control, disabled device selection and diagnosis text. No node, CUDA helper or real mining session is needed. Actual Windows process recovery under load remains a live acceptance item.

## Future live acceptance

Only after separate explicit permission for a real session, have the owner supply their public payout address through Settings. Verify node identity creation, loopback RPC, Mainnet height, worker PIDs, measured rate, load transitions, emergency stop, restart cancellation, persistence, network loss and recovery. Verify termination after killing the UI in a disposable test profile. Test thermal decisions with simulated sensors. Never intentionally overheat a GPU. Confirm any reward against independent finalized data before calling the MVP complete.

## 0.3.0 Smart Mining preview

Offline tests cover inactive defaults, active and idle boundaries, unavailable idle readings, schedule ceilings, thermal hysteresis, manual CPU/GPU switching and SQLite compatibility. The mocked UI checks a preset, changes its cooling threshold and verifies that schedule settings survive. Live GPU duty-cycle response and Windows input timing under load remain unverified.

## Weekly schedule

The offline suite checks local Sunday/Monday rollover, inherited defaults, overnight boundaries, manual days, invalid rules and SQLite round trips. Mocked UI coverage includes copying groups, clearing overrides, errors on unselected days, returning from another page and preserving Smart Mining. Actual GPU transitions at midnight have not been tested on hardware.

## Hybrid and multi-GPU preview

Run the offline Rust suite and npm run test:ui. The worker tests simulate separate CPU and GPU loads, missing and overheated secondary devices, stale samples, single block attribution, interruption of work on loss of sync, history aggregation and group shutdown. Mocked IPC checks selection of Hybrid and a second GPU, changing its ceiling, missing-device readiness, lockout during mining and switching back to GPU mode. Hybrid.png and Hybrid-hardware.png are generated under src-tauri/target/parity/screens with synthetic data. Multi-card CUDA assignment, independent workload response and recovery under load are pending [hardware acceptance](CONCURRENCY.md).

## 0.3.0 live engine check

The Windows supervisor completed three 600-second measured runs on an i5-13400F and one RTX 4060 Ti. CPU (one thread), GPU (75%) and Hybrid averaged 14.90, 2929.13 and 3040.36 MH/s respectively. All stopped normally without retries. No blocks were observed. These single trials do not establish a repeatable speedup or verify payouts. Physical multi-GPU operation remains untested.
