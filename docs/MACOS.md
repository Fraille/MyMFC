# Apple Silicon preview · 0.9.0-dev.3

The macOS overlay targets arm64 and leaves the shared Windows and Ubuntu version unchanged. This is a local, ad hoc signed development app. It has no Developer ID signature, notarization or automatic updates.

## Build on an Apple Silicon Mac

Install Xcode Command Line Tools, Node 24 with npm and stable Rust with the aarch64-apple-darwin toolchain. From the checkout run the following in a terminal with Cargo on PATH.

~~~sh
npm ci
npm run lint
npm test
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --ci --bundles app -- --locked
app=src-tauri/target/release/bundle/macos/MyMFC.app
codesign --verify --strict --deep "$app"
node scripts/check-wallet-worker.mjs "$app/Contents/MacOS/mymfc"
open "$app"
~~~

Use the local bundle without replacing anything in Applications. The app uses a separate preview identifier and profile under ~/Library/Application Support/com.fraille.mymfc.preview. Close exits by default. Only one instance can hold the profile lock.

## Wallet checks

Use only disposable empty accounts. This preview connects to Mainnet. Stop screen sharing before entering any password or recovery words. Privacy mode obscures the wallet in the app but macOS can still capture the screen.

1. Open My wallet → Create wallet. Generate 12 English words, record them offline and re-enter them. Check the full address and set a local password of 12 to 256 characters. Lock the view and verify that a wrong password fails.
2. To import a different account, choose Manage → Restore from phrase. Use a standard English BIP39 phrase with 12, 15, 18, 21 or 24 words for Sr25519, without an extra passphrase or derivation path. Verify the address before saving.
3. Choose Manage → Back up wallet. Enter the local password and a separate backup password. Use the native Save panel and a new .mymfc filename. Wait for readback verification. Keep a separate offline copy.
4. On an empty test profile, choose Restore from backup → Choose file. Verify the backup password and full address, then set a fresh local password. Existing accounts cannot be overwritten. Test cancellation, incorrect passwords and duplicate refusal.
5. For offline payment checks use the mocked UI and worker command above. The app reviews a real Mainnet payment when connected. Check the sender, recipient, amount, estimated fee and total. Cancel is the default in the native alert. Only Send MFC can proceed to the final network checks and signing. Never approve a live payment as a test.

Local keys use the shared Argon2id and XChaCha20-Poly1305 vault in wallet-v1.sqlite. Backups contain one encrypted account. The app stores public addresses, aliases, contacts and transaction metadata locally without encryption. The explorer at mf.life receives the selected address and requesting IP. Payment review also queries the Mainnet RPC service.

Mining and updates remain unavailable on macOS.

## Menu bar and Notification Center

Launch the bundled MyMFC.app. The bare executable has no notification identity. Select the MyMFC icon in the menu bar for Show MyMFC, Hide MyMFC and Quit MyMFC. Minimize uses the Dock.

1. In Settings turn on Keep running in the menu bar on close. Close the window and reopen it from the menu bar or Dock. Hiding locks the wallet view. Check that the preference survives a restart. If the menu cannot be created, closing exits.
2. In Settings → Notifications click Send test. Allow the macOS prompt to display a test without wallet details. Check Notification Center and click the alert to bring MyMFC forward. If delivery is blocked, check System Settings → Notifications → MyMFC and Focus. A successful request does not guarantee a visible banner.
3. Incoming, finalized and failed or expired alerts are off by default. Enable only the categories you want. Incoming alerts query public local and watch addresses at mf.life about once per minute, even when locked. The first poll sets a baseline. Only the latest 30 events are checked. Outgoing alerts check pending receipts without submitting payments.
4. Amounts are hidden by default. Privacy mode always masks amounts in new alerts. Previous notifications can remain visible in Notification Center or on the lock screen.
5. Quit MyMFC stops background checks. Disable the close preference to restore the default exit behavior.
