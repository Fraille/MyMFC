# Apple Silicon · 1.0.3-dev.1

The macOS overlay targets arm64. This local development app is ad hoc signed. The update signature is independent of Apple Developer ID and notarization. Both Apple distribution steps are pending.

## Download a development build

Sign in to GitHub, open [MyMFC desktop builds](https://github.com/Fraille/MyMFC/actions/workflows/desktop.yml) and download the aarch64 DMG for the desired commit. Check its SHA-256 against the job summary. Open the disk image, drag MyMFC to Applications and eject the image. Keep macOS protections enabled if Gatekeeper blocks the preview.

## Profile migration

For a build with the old `com.fraille.mymfc.preview` identifier (including 0.9.2-dev.8), back up the wallet, stop mining, finish pending transfers and quit the app completely. The old updater correctly rejects a different bundle identifier. Replace the app once using the 0.9.3-dev.1 DMG or later in Applications. Launch the new app and check the account list, settings, backup indicators and transaction history before use. Do not run the old copy again.

Before WebKit starts, the packaged build locks the old profile and moves its directory under `~/Library/Application Support` to `com.fraille.mymfc`. It also moves the matching WebKit directory under `~/Library/WebKit` when present. This preserves the complete SQLite file sets without copying chain data. If migration stops, quit all copies and retry. When two profiles exist, keep both and seek assistance. MyMFC never merges them. macOS may require new notification permissions. Debug builds skip this migration.

## Signed updates

Automatic restart requires a matching bundle identifier. Use the new identifier for all updates from 0.9.3-dev.1 onward. Earlier clients still use their original installation procedure. In **Settings → Updates** choose Preview for development builds, then **Check now** and **Download and verify**. Stop mining and finish wallet operations. Choose **Install and restart** and confirm in the native dialog. Cancel is the default.

Install MyMFC.app in a writable /Applications or ~/Applications folder. The supervisor mounts the verified DMG read-only, checks the bundle and stages it on the destination volume. It detaches the image before committing. After the original process exits, it exchanges the two bundles atomically and starts the new executable. If startup fails it tries to exchange them back and reopen the old version. If the reverse exchange fails, the previous bundle remains in a hidden .MyMFC- directory beside the installation. Gatekeeper and filesystem policy still apply. Do not disable system protections.

## Build on an Apple Silicon Mac

Install Xcode Command Line Tools, Node 24 with npm and stable Rust with the aarch64-apple-darwin toolchain. From the checkout run the following in a terminal with Cargo on PATH.

~~~sh
npm ci
npm run lint
npm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
scripts/build-macos-mining.sh
scripts/package-macos.sh
node scripts/desktop-package.mjs
app=src-tauri/target/release/bundle/macos/MyMFC.app
codesign --verify --strict --deep "$app"
node scripts/check-wallet-worker.mjs "$app/Contents/MacOS/mymfc"
open "$app"
~~~

Use the local bundle without replacing anything in Applications. The app uses the com.fraille.mymfc identifier and profile under ~/Library/Application Support/com.fraille.mymfc. Older preview builds that used com.fraille.mymfc.preview must be replaced manually (export and restore any test account with a .mymfc backup if needed). Close exits by default. Only one instance can hold the profile lock.

## Wallet checks

Switching to another application hides the wallet view. The native AppKit backup picker and confirmation dialog may take focus while the wallet stays covered. Enable Settings → Wallet security → Lock wallet on minimize to require the password again after switching apps or minimizing. See [Unix database access](SECURITY.md#unix-database-access) if a profile fails to open.

Use only disposable empty accounts. This preview connects to Mainnet. Stop screen sharing before entering any password or recovery words. Privacy mode obscures the wallet in the app but macOS can still capture the screen.

1. Open My wallet → Create wallet. Generate 12 English words, record them offline and re-enter them. Check the full address and set a local password of 8 to 256 characters. Lock the view and verify that a wrong password fails.
2. To import a different account, choose Manage → Restore from phrase. Use a standard English BIP39 phrase with 12, 15, 18, 21 or 24 words for Sr25519, without an extra passphrase or derivation path. Verify the address before saving.
3. Choose Manage → Back up wallet. Enter the local password and a separate backup password. Use the native Save panel and a new .mymfc filename. Wait for readback verification. Keep a separate offline copy.
4. On an empty test profile, choose Restore from backup → Choose file. Verify the backup password and full address, then set a fresh local password. Existing accounts cannot be overwritten. Test cancellation, incorrect passwords and duplicate refusal.
5. For offline payment checks use the mocked UI and worker command above. The app reviews a real Mainnet payment when connected. Check the sender, recipient, amount, estimated fee and total. Cancel is the default in the native alert. Only Send MFC can proceed to the final network checks and signing. Never approve a live payment as a test.

Local keys use the shared Argon2id and XChaCha20-Poly1305 vault in wallet-v1.sqlite. Backups contain one encrypted account. The app stores public addresses, aliases, contacts and transaction metadata locally without encryption. The explorer at mf.life receives the selected address and requesting IP. Payment review also queries the Mainnet RPC service.

## Apple Silicon CPU and Metal mining

The build script verifies the pinned MFC Miner 1.9.5 disk image, mounts it read-only and copies the signed ARM64 mfc-node 0.2.2 and MFCMetalMiner executables, Mainnet specification and notices. It accepts an optional local DMG path. No helper runs during packaging. A plain Tauri build omits the optional components. Rebuild with the script for mining. See [component provenance](../THIRD_PARTY_NOTICES.md).

- Open Settings → Mining components and choose Verify files. The app checks the bundled files at startup and before launching either executable. Check available disk space before initial sync. The database grows under the preview profile in node-data.
- Set a public Mainnet payout address in Settings or select Use for mining in Manage. No local wallet or private key is required. In Mining setup → Mining device choose CPU, Apple GPU · Metal or Hybrid · CPU + Metal. New profiles default to CPU with one thread. The app remembers the last selection and always opens idle.
- CPU uses the selected number of node mining threads. CPU temperature monitoring is unavailable.
- Metal runs one GPU worker and sets the node mining thread count to zero. Choose a GPU load of 25%, 50%, 75% or 100%, or use the schedule. This controls active time. Hardware shows temperature and reported hashrate. Only one integrated GPU is supported.
- Hybrid uses the selected CPU threads and the integrated GPU together. Work pauses on both devices if sync is lost. The total rate requires fresh readings from both workers. A GPU safety stop ends the whole session. CPU temperature is not monitored.
- In Metal or Hybrid mode, enable Adapt GPU workload under Smart Mining, select Silent, Balanced or Performance and click Apply Smart Mining. The active-use limits are 25%, 50% and 75% respectively. Idle delays are 5, 3 and 1 minutes. Manual or scheduled load remains the ceiling. Cooling reduces GPU load in 25-point steps. CPU threads stay fixed. The preference is off by default and has no effect in CPU mode.
- During Smart Mining, Quartz reports elapsed time since the last input without collecting event contents. Missing or late readings keep the active-use limit in effect.
- Selecting Metal enables read-only GPU temperature checks. Choose a stop limit from 65 to 85 °C. The hottest valid AppleSMC reading is rounded up. Missing readings, samples eight seconds old or a reading at the limit prevent mining. The upstream sensor list was verified on M4 Max and may be unavailable on other Macs. If Sensor unavailable persists, choose CPU manually.
- Start mining is a manual action. It creates a node network identity if needed and starts local sync. Mining waits for the expected genesis, connected peers, completed sync and a recent public Mainnet reference. Check Node, Logs, Hardware and History. Stop mining closes the gate and requests a normal shutdown. Emergency stop can require database recovery.
- Closing with menu bar mode enabled leaves an active session running. Use Stop mining or Stop and quit to stop. Keep the Mac awake during sync. Native sensor compatibility, node sync, live hashrate and rewards remain unverified in this preview.

## Hardware and energy estimates

In Metal and Hybrid modes, Hardware reads GPU utilization and the GPU share of unified memory from the Metal device’s I/O Registry statistics when available. These are system-wide readings. A 25% mining workload is a duty cycle, so measured utilization may differ. An unavailable statistic is shown separately from a measured zero.

Analytics → Energy uses optional CPU and GPU Energy Model counters during a manually started session. The preview loads the undocumented system IOReport interface dynamically. Its availability and compatibility can change with macOS. Only unambiguous CPU Energy and GPU Energy channels with recognized units are accepted. Multi-die systems with only per-die channels may show no data. Estimates cover the CPU and selected GPU across the system during measured intervals. They exclude other components and cannot measure power at the outlet. No administrator access or background helper is required.

## Menu bar and Notification Center

Launch the bundled MyMFC.app. The bare executable has no notification identity. Select the MyMFC icon in the menu bar to see session status, sync progress or hashrate and recent GPU readings when available. Use **Hide MyMFC**, **Show MyMFC** or **Open mining logs** to control the window. **Start mining** requires a manual click and uses saved settings. Normal and emergency stop remain separate actions. **Stop and quit** ends the session and exits.

1. By default, minimize sends the window to the Dock and close exits. In Mining setup or Settings, enable **Keep running in the menu bar on minimize or close**. You can change this during a session. Try minimizing and closing separately. Reopen the same window from the menu bar or Dock each time. Check that hiding locks the view only when Lock wallet on minimize is enabled. Check that the preference survives a restart. If the menu cannot be created, closing exits.
2. In Settings → Notifications click Send test. Allow the macOS prompt to display a test without wallet details. Repeat the test with permission already granted. No second authorization request should be made. Disable banners while keeping notifications enabled and confirm the banner warning. Restore banners and check both foreground and background delivery. Check Notification Center and click the alert to bring MyMFC forward. If delivery is blocked, check System Settings → Notifications → MyMFC and Focus. A successful request does not guarantee a visible banner.
3. Wallet, block, mining stop and node disconnect alerts are off by default. Enable only the categories you want. Incoming alerts query public local and watch addresses at mf.life about once per minute, even when locked. The first poll sets a baseline. Only the latest 30 events are checked. Outgoing alerts check pending receipts without submitting payments.
4. Amounts are hidden by default. Privacy mode always masks amounts in new alerts. Previous notifications can remain visible in Notification Center or on the lock screen.
5. Stop and quit stops background checks. Disable background mode to restore the default exit behavior.


### Update notification checks

With a newer signed release on the selected channel, enable startup checks and update notifications, then quit and reopen the installed app. Check Notification Center. Manual **Check now** displays the result in Settings only. No update notification is expected when the installed release is current. Verify that denying notifications leaves update discovery working. Use **Send test** to distinguish a permission problem from disabled banners. Acceptance by macOS does not guarantee a visible banner.
