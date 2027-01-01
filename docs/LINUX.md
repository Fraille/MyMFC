# Ubuntu preview 1.0.1-dev.1

Target: Ubuntu 26.04 x86-64, WebKitGTK 4.1. This is an unsigned development package. Windows continues to use its existing installer and wallet flow.

## Download a test installer

The published 0.8.0-dev.3 installer predates these background controls. Use a build from the updated development sources for the steps below.

On Ubuntu Desktop 26.04 amd64, sign in to GitHub and open a successful [desktop build](https://github.com/Fraille/MyMFC/actions/workflows/desktop.yml). Download the standalone .deb under Artifacts. Open it with App Center and choose Install, then launch MyMFC from Applications. Use a clean test profile without the optional mining package. This unsigned preview does not include the node or CUDA helper.

Every push to dev triggers an Ubuntu build alongside Windows and macOS. The workflow checks the package payload, simulates installation and keeps the installer for 30 days. It does not create a release.

## Scope

- Create a local wallet or import a recovery phrase. Choose a local password. To transfer accounts between profiles, use Manage to export a password-encrypted .mymfc file, then Restore from backup with a new local password. New files are owner-only and existing files cannot be overwritten. Public watch addresses are still supported. Check the entire address before sharing the receive QR. Watch access does not establish ownership.
- The selected address is queried at mf.life. The app shows available, reserved and total balances, recent activity, contacts and public network data. Privacy mode hides the wallet UI. Linux screen capture is not blocked.
- Rust checks the WebView command allowlist before dispatch. The isolated wallet worker handles key operations. Review the Mainnet transaction details in the native GTK dialog. Cancel is the default. Closing the dialog or losing access to the parent before prompting cannot approve a payment. The updater only accepts signed MyMFC Ubuntu amd64 packages.
- Switching away from MyMFC covers the wallet. Enable Settings → Wallet security → Lock wallet on minimize to require the password again after switching apps or minimizing. Native GTK backup and payment dialogs can take focus while the wallet remains covered. Stop screen sharing before entering recovery words or passwords. See [Unix database access](SECURITY.md#unix-database-access) for file checks.
- The default data directory is ~/.local/share/com.fraille.mymfc. The watch list is in history.sqlite and contacts are in wallet-v1.sqlite. Nicknames use local WebView storage. Closing exits by default. Tray mode is opt-in and requires a registered indicator.
- The profile must be a real directory owned by the user and not writable by other users. Start without sudo. WebKit can pre-create the directory, so startup restricts the creation mask and tightens owner-controlled profile permissions before opening SQLite.

## Optional mining components

For ASERT, stop mining and quit MyMFC. Install the separate `mymfc-mining_1.10.4-1_amd64.deb` artifact from the same desktop build using App Center or the apt command below. This upgrades the 1.10.2 package without changing the user profile. Skip the build command if you already downloaded the package. Verify files in Settings before starting. No helper is started by the package.

Ubuntu amd64 uses the upstream [Linux 1.10.4 preview](https://github.com/TheHmmka/MFCMiner/releases/tag/v1.10.4-linux-preview). Build the companion package as a regular user. The script checks the upstream deb hash before extraction and three individual hashes before packaging. It never installs or runs upstream software. Pass a local copy of the upstream deb as an optional argument for offline builds.

~~~sh
bash scripts/build-linux-components.sh
sudo apt install ./mymfc-mining_1.10.4-1_amd64.deb
~~~

Settings → Mining components → Verify files checks the root-owned directory /usr/lib/mymfc/mining/1.10.4 and each file. The same checks run before starting a session. The application does not install a service or start mining on launch. Choose a public Mainnet payout address in Settings or Manage. Select CPU, NVIDIA CUDA or Hybrid in Mining setup. Start mining explicitly. A local node synchronizes first. The existing supervisor checks Mainnet genesis, sync and peers before allowing work. Node data stays in the private profile across restarts.

CPU mode needs no NVIDIA driver. CUDA and Hybrid require a compatible NVIDIA driver with /usr/bin/nvidia-smi, compute capability 7.5 or newer and a valid temperature. Missing sensors or overheating stop GPU sessions. Development builds read the optional [Linux powercap](https://docs.kernel.org/power/powercap/powercap.html) energy_uj counter for a single intel-rapl package-0 zone. Analytics → Energy requires read access as the current user and valid power readings for all selected GPUs. Restricted counters, multiple packages and counter resets leave gaps. Keep system permissions intact and run MyMFC as a regular user. Quitting requests a normal stop. Emergency stop signals tracked workers using Linux pidfds. Use a native Ubuntu desktop for hardware acceptance.

## Smart Mining on dev

In Mining setup, choose GPU or Hybrid and enable Adapt GPU workload. Apply a profile or adjust the active cap, idle interval and cooling margin. The policy defaults to off. It affects GPU duty cycles only. A session still requires a manual start.

The Linux adapter requests elapsed milliseconds from GNOME Mutter over the session bus. A missing service, denied request, invalid response or timeout applies the PC use cap. No previous idle result is reused. Thermal control and per-device limits can reduce load further. Native GNOME Wayland and X11 checks remain pending.

## Signed updates

The automatic restart flow requires an installed 0.9.2-dev.5 or newer. Earlier clients still use their original installation procedure. In **Settings → Updates** choose Preview for development builds, then **Check now** and **Download and verify**. Stop mining and finish wallet operations. Choose **Install and restart** and confirm in the native dialog. Cancel is the default.

Requires the installed my-mfc amd64 Debian package, /usr/bin/mymfc, pkexec and a graphical authorization agent. Keep the current signed package and signature available in its GitHub release. MyMFC downloads and authenticates them for rollback before quitting. Ubuntu may request separate approval for installation and rollback. Only dpkg runs elevated. If authorization is denied or packages are broken, check the installed version and reinstall the trusted package manually if necessary. The optional mining package is separate.

## Tray and notifications

- **Keep running in the tray on minimize or close** is off by default. Change it in Mining setup or Settings, even during a session. Ubuntu needs the Ayatana library and a running StatusNotifier host, such as the AppIndicator extension on GNOME. Allow a few seconds for registration. If unavailable, minimize works normally and closing exits. A saved preference takes effect again when the indicator returns.
- **Hide MyMFC** hides the window once without changing the preference. **Show MyMFC** restores it. **Open mining logs** also opens the console. The menu shows session status, sync progress or hashrate and recent GPU readings when available. It offers manual start, normal stop, emergency stop and **Stop and quit**. Hiding leaves active sessions running. If the host disappears or stops responding while the app is hidden, the window should reopen automatically.
- **Settings → Notifications** has separate switches for incoming, finalized, failed or expired transfers, local blocks, mining stops and lost connections. All alerts start off. Amounts start hidden and Privacy mode overrides visible amounts. Incoming monitoring queries mf.life for all saved wallet addresses, including watch-only addresses, even with the wallet locked. See [notification privacy](SECURITY.md#desktop-notifications).
- **Send test** sends only a fixed test message. Acceptance by the desktop service does not guarantee a banner. Check notification settings, lock-screen visibility and Do Not Disturb.

### Native desktop checklist

Use an empty profile on a disposable Ubuntu desktop without the optional mining package. Repeat under GNOME Wayland and X11. Record the session type, desktop version and AppIndicator extension state. No node, hardware, keys or payments are needed.

1. Build as below. Without installing the deb, run the following from the checkout to keep the real session bus and use temporary app data.

   ~~~sh
   profile=$(mktemp -d)
   XDG_DATA_HOME="$profile/data" XDG_CONFIG_HOME="$profile/config" XDG_CACHE_HOME="$profile/cache" ./src-tauri/target/release/mymfc
   ~~~

2. With a working host, check the idle menu. Enable tray mode, minimize, restore with Show MyMFC, close, then reopen with Open mining logs. Check that the same window returns. Do not select Start mining.
3. With the window hidden, disable the host. Expect automatic restoration within several seconds. Close while unavailable and check the process exits. Relaunch with the same temporary profile, enable the host again and check the saved preference. Use Stop and quit to exit.
4. Check the seven notification switches, Send test, Privacy mode and persistence after reopening. With notifications silenced, distinguish service acceptance from a visible banner. With the service absent, expect an error and a working Settings page. Leave incoming monitoring off during offline checks.

## Build and check

Use a checkout on a native Linux filesystem. Tested with Node 24.24, npm 11 and Rust 1.101. Linux Vite builds generate a separate dependency inventory from the locked Cargo graph. The Tauri Linux overlay selects the deb bundle.

~~~sh
sudo apt-get update
sudo apt-get install build-essential pkg-config libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev libxdo-dev
npm ci
npm run lint
npm test
npm run tauri build -- --ci --bundles deb -- --locked
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
node scripts/check-wallet-worker.mjs src-tauri/target/release/mymfc
~~~

For a package smoke test without installed mining components, run as a non-root user from the repository root. This test runs the trusted extracted executable in an isolated X server with a fresh home. It uses disposable local accounts and the public address fixture from wallet.rs and can contact the public Explorer. It never accesses a real wallet.

~~~sh
sudo apt-get install xvfb xauth xdotool dbus-x11 fonts-dejavu-core at-spi2-core python3-gi python3-pil gir1.2-atspi-2.0 gir1.2-gtk-3.0
deb=src-tauri/target/release/bundle/deb/MyMFC_1.0.1-dev.1_amd64.deb
apt-get -s install "./$deb"
bash tests/linux-ui.sh "$deb"
xvfb-run -a dbus-run-session -- cargo test --manifest-path src-tauri/Cargo.toml --locked native_cancel -- --ignored
~~~

Screenshots go to src-tauri/target/linux-ui. To install a trusted local build on a compatible machine, use sudo apt install with the path to the deb, then launch MyMFC from the desktop menu or run mymfc.

The 0.9.1-dev.5 Xvfb checks for focus changes, manual locking and restore and repair of legacy permissions require a new native Ubuntu run. The harness uses only its temporary home directory.

## Verification record

Ubuntu 26.04.1 on WSL2, WebKitGTK 2.52.6, Xvfb, software rendering. The native test covers mining navigation, invalid address rejection, adding and removing a public address, receive QR, clipboard, hiding balances, privacy mode, contacts, reopening after interruption, network views, settings, 1216×814 and 800×580 layouts, profile and database permissions. The test also opens phrase generation, imports a public test phrase, exports a backup and restores it into a fresh profile. The GTK test exercises Cancel and Send with offline data. The wallet worker checks synthetic creation, recovery, password rotation, backup corruption, sender mismatch and an offline signature. No transfer was broadcast.

The deb passed a package dependency simulation and payload checks. Actual installation, removal and upgrades on a clean Ubuntu desktop, Wayland, hardware rendering, live payments and mining remain unverified. The worker shutdown test uses sleep processes. No live node, GPU query or mining helper is required. Use disposable accounts.
