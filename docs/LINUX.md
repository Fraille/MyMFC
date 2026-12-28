# Ubuntu preview 0.8.0-dev.3

Target: Ubuntu 26.04 x86-64, WebKitGTK 4.1. This is an unsigned development package. Windows continues to use its existing installer and wallet flow.

## Scope

- Create a local wallet or import a recovery phrase. Choose a local password. To transfer accounts between profiles, use Manage to export a password-encrypted .mymfc file, then Restore from backup with a new local password. New files are owner-only and existing files cannot be overwritten. Public watch addresses are still supported. Check the entire address before sharing the receive QR. Watch access does not establish ownership.
- The selected address is queried at mf.life. The app shows available, reserved and total balances, recent activity, contacts and public network data. Privacy mode hides the wallet UI. Linux screen capture is not blocked.
- Rust checks the WebView command allowlist before dispatch. The isolated wallet worker handles key operations. Review the Mainnet transaction details in the native GTK dialog. Cancel is the default. Closing the dialog or losing access to the parent before prompting cannot approve a payment. Windows updates remain disabled.
- The default data directory is ~/.local/share/com.fraille.mymfc. The watch list is in history.sqlite and contacts are in wallet-v1.sqlite. Nicknames use local WebView storage. Closing exits. There is no tray or background mining.
- The profile must be a real directory owned by the user and not writable by other users. Start without sudo. WebKit can pre-create the directory, so startup restricts the creation mask and tightens owner-controlled profile permissions before opening SQLite.

## Optional mining components

Ubuntu amd64 uses the upstream [Linux 1.10.2 preview](https://github.com/TheHmmka/MFCMiner/releases/tag/v1.10.2-linux-preview). Build the companion package as a regular user. The script checks the upstream deb hash before extraction and three individual hashes before packaging. It never installs or runs upstream software. Pass a local copy of the upstream deb as an optional argument for offline builds.

~~~sh
bash scripts/build-linux-components.sh
sudo apt install ./mymfc-mining_1.10.2-1_amd64.deb
~~~

Settings → Mining components → Verify files checks the root-owned directory /usr/lib/mymfc/mining/1.10.2 and each file. The same checks run before starting a session. The application does not install a service or start mining on launch. Choose a public Mainnet payout address in Settings or Manage. Select CPU, NVIDIA CUDA or Hybrid in Mining setup. Start mining explicitly. A local node synchronizes first. The existing supervisor checks Mainnet genesis, sync and peers before allowing work. Node data stays in the private profile across restarts.

CPU mode needs no NVIDIA driver. CUDA and Hybrid require a compatible NVIDIA driver with /usr/bin/nvidia-smi, compute capability 7.5 or newer and a valid temperature. Missing sensors or overheating stop GPU sessions. Linux has no idle-based Smart Mining, Windows energy counters, desktop alerts or tray. Close requests a normal stop. Emergency stop signals tracked workers using Linux pidfds. Use a native Ubuntu desktop for hardware acceptance.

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
deb=src-tauri/target/release/bundle/deb/MyMFC_0.8.0-dev.3_amd64.deb
apt-get -s install "./$deb"
bash tests/linux-ui.sh "$deb"
xvfb-run -a dbus-run-session -- cargo test --manifest-path src-tauri/Cargo.toml --locked native_cancel -- --ignored
~~~

Screenshots go to src-tauri/target/linux-ui. To install a trusted local build on a compatible machine, use sudo apt install with the path to the deb, then launch MyMFC from the desktop menu or run mymfc.

## Verification record

Ubuntu 26.04.1 on WSL2, WebKitGTK 2.52.6, Xvfb, software rendering. The native test covers mining navigation, invalid address rejection, adding and removing a public address, receive QR, clipboard, hiding balances, privacy mode, contacts, reopening after interruption, network views, settings, 1216×814 and 800×580 layouts, profile and database permissions. The test also opens phrase generation, imports a public test phrase, exports a backup and restores it into a fresh profile. The GTK test exercises Cancel and Send with offline data. The wallet worker checks synthetic creation, recovery, password rotation, backup corruption, sender mismatch and an offline signature. No transfer was broadcast.

The deb passed a package dependency simulation and payload checks. Actual installation, removal and upgrades on a clean Ubuntu desktop, Wayland, hardware rendering, live payments and mining remain unverified. The worker shutdown test uses sleep processes. No live node, GPU query or mining helper is required. Use disposable accounts.
