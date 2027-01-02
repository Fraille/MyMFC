# MyMFC User & Feature Guide

MyMFC is an all-in-one desktop app for MFCoin 2.0. Choose the tools you need to manage your wallet, mine MFC, and explore the network. This guide covers `1.0.3-dev.1`. See [README](../README.md) for the project overview and download links.

## Choose your layout

On first launch with 0.9.2-dev.7 or later, choose the sections to display. Select only **Wallet** for accounts, contacts and transfers, or check all five boxes to restore every section. Mining groups the dashboard, setup, hardware, analytics, history, node and logs. Network overview, Miners and Blocks are independent. Choose a start page or leave it on Automatic. Automatic prefers the wallet on Ubuntu and macOS and the dashboard on Windows when available.

Use **Settings → Appearance → Save layout** to change the sidebar and the next start page. Settings stays available. This controls visibility on the current device. It does not remove components, delete accounts, disable native tray actions or change notification preferences. Active mining retains stop controls.

Use **Feedback** in the sidebar to open [the feedback form](https://fraille.com/feedback/mymfc) in your browser.

## Development installers

Every push to `dev` starts [MyMFC desktop builds](https://github.com/Fraille/MyMFC/actions/workflows/desktop.yml). Sign in to GitHub, open the run for the desired commit and choose the installer under **Artifacts**. Compare the file's SHA-256 with the matching job summary. Artifacts expire after 30 days. Public pre-releases are published separately.

| Platform | Artifact | Installation |
| --- | --- | --- |
| Windows 11 x64 | `MyMFC_1.0.3-dev.1_x64-setup.exe` | Run the current-user setup. Mining components are optional. |
| Ubuntu 26.04 amd64 | `MyMFC_1.0.3-dev.1_amd64.deb` | Open in App Center. The mining package is separate. |
| Apple Silicon | `MyMFC_1.0.3-dev.1_aarch64.dmg` | Open the image and drag MyMFC to Applications. The app includes the verified ARM64 helpers. |

These builds are for testing. Windows and Ubuntu installers are unsigned. The macOS app is ad hoc signed and has no Apple notarization. Automated builds do not use private release keys. See [build checks](TESTING.md#desktop-builds-and-icons) for details.

On Ubuntu and macOS, open Mining setup or Settings to keep MyMFC running when you minimize or close the window. The tray or menu bar shows session status and lets you reopen logs, manually start or stop mining, or stop and quit. Background mode is off by default and never starts mining.

## macOS preview

The [Apple Silicon development build](MACOS.md) supports encrypted local wallets, phrase import, portable backups, watch addresses, QR codes, contacts and Mainnet transfers. The app uses a separate preview profile and requires native AppKit confirmation before signing. [Menu bar controls and wallet alerts](MACOS.md#menu-bar-and-notification-center) are available in Settings. The [CPU and Metal build](MACOS.md#apple-silicon-cpu-and-metal-mining) includes a native ARM64 node. Mining requires a manual start and Mainnet sync. Apple GPU and Hybrid mining require a supported GPU temperature sensor. Optional Smart Mining adjusts Metal load based on activity and temperature. Live mining remains unverified. Screen capture remains possible. Use disposable accounts during development.

## Ubuntu preview

The unsigned Ubuntu build supports encrypted local accounts, backup and recovery, watch addresses, contacts and network views. Mainnet payments require a native GTK confirmation. The [optional mining package](LINUX.md#optional-mining-components) adds the local node, CPU, NVIDIA CUDA and Hybrid modes. The development branch includes Smart Mining for GPU and Hybrid with an active-use cap when idle detection is unavailable. Linux also supports [AppIndicator tray controls and desktop notifications](LINUX.md#tray-and-notifications). Native desktop acceptance and live mining on Ubuntu await validation. Linux does not block screen capture. Use disposable accounts while testing. The remaining feature descriptions apply to Windows.

## Wallet (0.6.0 development)

Open Wallet → My wallet to receive native MFC at an existing Mainnet address. A payout address only appears in Wallet after you explicitly add it. Dashboard still shows its public balance. Use Receive to show the QR code. In Wallet → Manage, choose Watch address to add a public mfcx address. Rename saves an optional local nickname in the app WebView storage. Check the full address before any payment. Wallet details can be switched to mining controls without closing the wallet. Verify the full address against your own wallet before sharing the QR code. Anyone can watch a public address. Only the owner of the keys can spend its funds.

On the first visit to Wallet after launch, the first local account opens without a password by default. Anyone who can restart MyMFC can view it, even after a manual lock. On shared computers enable **Require wallet password on startup**.

In **Settings → Wallet security**, these independent options start off:

- **Require wallet password on startup** prompts on the first wallet visit after a full restart.
- **Lock wallet after inactivity** accepts 1 to 1440 whole minutes. The initial interval is five minutes. Time hidden counts.
- **Lock wallet on minimize** applies to minimizing or hiding to the tray.

Switching accounts, leaving Wallet and enabling privacy mode still lock the view. Select Lock now to close the view immediately. Newly created and restored accounts open directly. Viewing never authorizes spending. Public addresses, nicknames and watch-only data can still be visible. Use privacy mode to hide the entire wallet.

On Ubuntu and macOS, switching away covers the wallet and clears unsaved forms. It also locks the view if Lock wallet on minimize is enabled. Native backup and payment prompts temporarily cover the wallet while their operation is in progress. Screen capture remains possible while the wallet or a prompt is visible. Stop screen sharing before using recovery words or passwords.

On Windows the app requests capture exclusion for the main window while Wallet is open. If the request fails, the wallet stays hidden. This does not protect other dialogs or every capture method.

Local passwords accept 8 to 256 characters. Backup passwords still require 12 to 256 characters. Before downgrading to a build that requires 12 characters, change any shorter local password to at least 12 characters.

Wallet → Manage → Change password requires the current password and a different new password of 8 to 256 characters. It re-encrypts only the selected local copy. The address and recovery phrase stay unchanged. Each .mymfc backup keeps its own password.

The wallet displays total, spendable and reserved balances and native MFC activity from the 30 latest Explorer entries. The selected address is sent to mf.life for public information. Privacy mode hides the wallet view. The QR code contains only the public address and is generated locally. Never enter secrets in the watch-address field.

### Local accounts (experimental)

Use only empty development accounts. Do not import a funded account or send funds to this preview. A [developer security review and Testnet 2 transfer](WALLET-AUDIT.md) cover the backend. A user-confirmed desktop Mainnet transfer was also verified against a finalized block. Independent security review remains outstanding.

Create account generates 12 English words locally. Write them down offline, confirm the complete phrase, check the address and choose a unique password. Restore from phrase accepts an English BIP39 phrase for a standard Sr25519 account without a derivation path or extra passphrase. Compare the displayed address with the original before saving. Verify password checks the encrypted copy and leaves the account locked. The local password is separate from the recovery phrase. Keep the phrase safe because the application cannot display it again. The native MFC transfer flow is experimental.

Key derivation, decryption and signing run in a separate short-lived process. Recovery words and passwords still pass through the application. See [the wallet process boundary](SECURITY.md) before testing.

### Encrypted backups

1. In Wallet → Manage, select a local account and check the full address. Choose Back up wallet. Enter the current local password and a separate strong backup password twice. Select Save backup and use a new .mymfc filename in the Windows dialog.
2. Wait for confirmation that the saved file was read back and verified. If saving fails, keep your previous copy and retry with a different filename. Store the file and password separately. Keep the recovery phrase offline as an independent fallback.
3. To check the copy, choose Restore from backup → Choose file, enter its backup password and select Verify backup. Compare the full address with your records. You can cancel here. A duplicate account will not be replaced.
4. To import on a new installation, choose a new local password different from the backup password and confirm Restore account. The address is looked up at mf.life after import. Mining payout settings are unchanged.

Each file backs up one local Mainnet account. Names, watch lists, receipts, pending payment tracking and mining settings are excluded. Check Mainnet history before retrying any previous payment on another installation. Anyone with the file and backup password can spend the funds. Changing a local password cannot revoke a backup.

### Desktop notifications

**Settings → Notifications → MFCoin network → Important Mainnet alerts** is on by default for new and upgraded profiles. Turning it off stops feed checks and the choice persists across restarts. On macOS, the first alert may prompt for notification permission. When enabled, MyMFC reads the [official Atom feed](https://mf.life/alerts/feed.xml) at startup and every 15 minutes while running, including in the tray. The request contains no wallet address. Use **View official alerts** to open the [official notices](https://mf.life/alerts/).

The first check skips historical notifications except action requests updated in the last 30 days. Subsequent checks report new or revised Mainnet and network notices from the last seven days, plus action requests from the last 30 days. MyMFC groups each batch into one desktop notification. Settings shows up to three recent titles, prioritizing action requests. A feed error marks previous notices as outdated. Testnet, wallet releases, treasury announcements and ordinary news are excluded. No notice can install software, start mining or authorize a payment.

Open Settings → Notifications. Enable each alert separately. Settings save immediately, including during active mining. Send test requests a generic notification without wallet data. Desktop notification settings and Do Not Disturb control presentation. MyMFC must stay open, including in the tray.

Incoming alerts use public addresses for local and watch-only accounts at mf.life, including while the wallet view is locked. The first successful check per account establishes a baseline. Subsequent checks run about once a minute and sum finalized incoming transfers and deposits per account from the latest 30 Explorer entries. Older events or events during downtime can be missed. Outgoing alerts track pending MyMFC receipts until finalized, failed or expired. They never submit a payment.

Block alerts report local observations before reward verification. Stop alerts cover emergency stops, safety stops and fatal session errors. Connection alerts require a previous connection, then 15 seconds without peers or RPC, or an unexpected node exit. They reset on reconnect.

All alerts default to off. Amounts default to hidden. Privacy mode overrides visible amounts for new alerts. The desktop can retain earlier notifications and show them on the lock screen.

### Contacts and MAX

Wallet → Contacts stores public Mainnet addresses and names on this computer. Search by name or address. Rename changes only the label. Add a new contact to use another address. Removing a contact does not remove a wallet or change mining payouts. Contacts are shared by this profile and excluded from encrypted backups. Never put secrets in contact names.

Select Send on a contact with a local wallet open or choose Saved contact in the transfer form. Check the full recipient address. MAX fills the amount using a fresh spendable balance, estimated fee and a 0.001 MFC reserve. Changing recipient clears the MAX estimate. Calculation sends fee queries to the Mainnet RPC and does not authorize a transfer. Review the exact amount and remaining balance again before approval. The actual fee can change.

### Send MFC

Only a local account can open Send. Enter a different Mainnet recipient and a positive decimal amount with up to 12 decimal places. Smallest unit fills 0.000000000001 MFC without submitting. An empty recipient requires at least 0.001 MFC. The app never increases the amount automatically. Review transfer sends the public addresses and proposed amount to the Mainnet RPC for an estimate. Check the full addresses, fee, total and remaining balance. The account must retain at least 0.001 MFC. Edit, Cancel or leaving the review does not submit a transaction.

Confirm and send requires the local password and can move real funds. Verify both full addresses, amount and fee in the separate Windows dialog. No is selected by default. Both the review and the Windows dialog warn when the estimated fee exceeds the payment. The app checks the fee, balance and account nonce again. A change or a two-minute timeout requires a fresh review. Actual fees may vary at execution. Pending or Uncertain means the result is unknown. Reopen the same local account to resume checks. Never resend solely because the network timed out. Finalized indicates successful execution. Failed may still incur a fee. Expired means no match was found in the checked finalized blocks. Verify history before starting a new transfer.

Changing the selected account leaves mining settings unchanged. While idle, choose Use for mining and confirm to replace the payout address. This does not start mining. Remove only forgets an additional local watch entry.

## Advanced Analytics (0.4.0)

Open Mining → Analytics to compare CPU, GPU and Hybrid sessions over 1h, 6h, 24h, 7d or 30d. Performance weights averages by sample count. Energy estimates consumption and efficiency only during measured intervals. Enter a price per kWh in your currency to estimate costs. The price stays on this computer. A dash indicates missing data.

Energy covers the Intel CPU package via Windows EMI and selected GPUs. Other components and power supply losses are excluded. Older sessions lack paired readings. Probability uses the selected average rate and current network conditions to estimate the chance of at least one block during continuous mining. It cannot predict payouts.

In Energy, switch the chart between average power (W), measured energy per interval (Wh) and mining efficiency (MH/J). Hover to see the interval start in local time, the result and the number of measured seconds. A partial interval may have fewer Wh simply because it was measured for less time. Empty intervals break the line. These charts require 0.4.0 energy readings.

Difficulty shows Mainnet history for 7, 30 or 90 days using the same Explorer data as Network. It works without local sessions. The chart shows eight-hour readings and the table compares recent intervals. The change at the top compares the first and last available readings. Local mode filters do not apply to network history.

Mining luck compares observed local finds with estimated blocks at today's network rate and block interval. It uses consecutive positive readings up to 15 seconds apart. Gaps and finds outside measured intervals are excluded. The ratio can fluctuate sharply in short runs. The estimate does not reconstruct historical network difficulty.

Choose Export CSV beside Session comparison to save a fresh snapshot of the selected mode and period in Downloads. Each session has one row. Start times are Unix seconds, work is measured in estimated hashes and component energy in joules. Empty fields mean unavailable measurements. Files exclude addresses, device names and the local tariff.

## Weekly GPU schedule

In Mining setup → GPU schedule, enable Use schedule. Keep Every day for the original daily settings or select Weekly and choose a day. Each local calendar day has two start times and two loads. A day's rules apply from midnight, including the period before its first transition. Days without overrides follow Every day.

Use Copy to apply the selected day to weekdays, weekends or all seven days. Reset day removes one override. Manual load uses the regular GPU setting for that day. Click Apply schedule to save the whole week. Switching to Every day preserves the overrides. Clearing Use schedule disables both modes. Smart Mining can reduce the resulting base. These controls never start mining.

## Hybrid and multiple NVIDIA GPUs

In Mining setup choose CPU, GPU or Hybrid. CPU uses the selected thread count. GPU runs the primary NVIDIA card plus any checked cards. Hybrid runs the same set of GPUs alongside CPU threads in one node session. Select devices while stopped. Existing CPU and single-card preferences carry over. The engine passed CPU, single GPU and single GPU Hybrid trials. Multi-GPU testing used simulated devices.

GPU limits cap the manual or scheduled base. Smart Mining can reduce each card independently. Temperature protection covers only the GPUs. A missing sensor or an overheated selected card stops the whole group. Stop and emergency stop also affect the entire group. An eligible process failure uses the same bounded session recovery policy.

The control panel lists individual rates. The total requires a fresh positive reading from every selected device. Hardware shows the worker processes, drivers, temperatures and per-card efficiency. History lets you expand the average rate to inspect individual devices. GPU power is the sum across selected cards. Temperature is the hottest selected GPU. Blocks are counted once at the node. See [CPU and CUDA concurrency](CONCURRENCY.md) for hardware acceptance limits.

## Smart Mining preview

Smart Mining is off by default. Under Mining setup, select Adapt GPU workload, choose a profile and click Apply Smart Mining. The base is the manual GPU load or the current scheduled load. The right panel shows the resulting workload setting during mining. The percentages control the CUDA duty cycle. They do not measure GPU utilization.

| Profile | Maximum during PC use | Idle interval | Cooling begins below the safety limit |
| --- | --- | --- | --- |
| Silent | 25% | 5 min | 15 °C below |
| Balanced | 50% | 3 min | 10 °C below |
| Performance | 75% | 1 min | 5 °C below |

Edit individual values to customize a profile. The active cap can never raise the base. The app requests elapsed idle time from Windows or the GNOME Mutter idle monitor on Linux. It does not record input events. If idle time is unavailable, the active cap applies. Cooling reduces load in 25 percentage point steps down to 25%. The separate GPU safety stop remains in force. CPU mining ignores these preferences. Smart Mining cannot start a session.

## Stability & Recovery

Mining only begins when you start it. While a session is active, losing peers or a valid network reference pauses work until the node is ready again. Dashboard explains the current wait. A worker exit, an unresponsive node, stalled catch-up or sustained lack of positive hashrate can trigger up to three retries per session, after 5, 15 and 45 seconds. Each retry restarts the local node and, in GPU mode, its worker after synchronization. Your history stays in one session.

Use Cancel recovery in the right panel to end the session during a countdown. Stop, emergency stop, quitting, temperature protection and missing GPU sensors all prevent automatic retries. Closing to the tray keeps the app running. Reopening after an interruption leaves mining off. Check Node for the retry count and Logs for details.

## Concept 07 navigation

Dashboard shows local measurements over 1, 6 or 24 hours. Click Public balance for exact amounts and payout details. The eye hides sensitive fields on screen for this run. It does not change storage, clipboard access or network lookups. Mining setup includes schedules and restart. Hardware shows device details. History lists sessions and matched payouts. Network groups Overview, Miners and Blocks. System groups Node, Logs and Settings. The right panel holds start, stop, device and load controls.

Local markers begin with the Concept 07 build. A marker records when the node reported a find. A block number is derived from the parent header when available. An address payout match at height + 10 is indirect evidence only. It cannot prove which device earned a reward. Earlier session totals remain available without fabricated timestamps.

## Windows mining preview

Use one local Windows build. Close MyMFC before rebuilding. For isolated UI checks, use `npm run test:ui`. Publish development builds as GitHub pre-releases only.

To rebuild from the repository root, use PowerShell.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $PWD 'src-tauri\target'
$env:CARGO_BUILD_JOBS = '2'
npm run tauri build
```

## Mainnet mining upgrade · 1.0.1 Beta

Stop mining before upgrading. Mainnet changes its difficulty rule at block 632,700. Do not use older Windows or Linux miners after activation. Wallet-only users need no mining components. Keep the existing node key, chain specification and database during the upgrade.

- Windows in-app updates refresh existing components in a separate 1.10.4 directory. If the download fails, rerun Setup with Mining components selected.
- Ubuntu users must upgrade the separate [mymfc-mining package](LINUX.md#optional-mining-components). Updating the wallet package alone does not install it.
- Apple Silicon builds include the verified node and Metal helper.

Check Settings → Mining components → Verify files before manually starting a session. MyMFC refuses missing or mismatched binaries. If an older node ran past activation and synchronization stalls, stop mining and consult the [official recovery notice](https://mf.life/alerts/). Never remove your application profile.

## Checking for updates

**One-time Mac migration.** Older Apple Silicon previews using the preview bundle ID need one manual replacement. Follow the [profile migration instructions](MACOS.md#profile-migration) first.

**Updater key change:** Install 0.9.2-dev.3 or later manually on every platform. Older builds cannot authenticate the new signing identity.

Open **Settings → Updates** and choose **Check now**. Stable is the default for regular releases, including MyMFC 1.0.2 Beta. The first upgrade from a legacy Preview profile to 1.0.2 switches to Stable once. You can then explicitly select Preview and keep that choice across updates. Preview includes development builds and release candidates. For the same base version, development builds precede release candidates and the final version comes last. Starting with 0.9.3-dev.1 you can read GitHub notes before installing and see download progress. Notes are unsigned plain text. Startup checks and notifications of available updates default to on. Automatic downloads default to off. Previously saved choices are retained. Installation requires confirmation. MyMFC checks up to 30 public GitHub releases. Stop mining and finish wallet operations and pending transfers before installation. Keep an encrypted backup.

- **Ubuntu amd64 and Apple Silicon** — starting with an installed 0.9.2-dev.5, choose **Download and verify** and **Install and restart**. After native confirmation MyMFC prepares recovery, replaces the application and starts the new version. Ubuntu requests system authorization. If startup fails, MyMFC attempts to restore the previous application. Updating *to* dev.5 from dev.4 still uses the previous manual installer flow. See [Ubuntu](LINUX.md#signed-updates) and [macOS](MACOS.md#signed-updates).
- **Windows x64** requires the first updater-enabled setup to be installed manually. Portable copies update manually. Installed copies use **Install and restart** and a Windows confirmation. Tauri checks the installer signature and signed version before offering installation and again before setup. Windows Authenticode signing is separate.

Release metadata is advisory. Verified packages remain in memory until handoff, replacement or exit. See [update security](SECURITY.md#desktop-updates) and [release signing](TESTING.md#unix-update-packages).

## Run an existing Windows build

Launch `src-tauri/target/release/mymfc.exe` or use `src-tauri/target/release/bundle/nsis/MyMFC_1.0.3-dev.1_x64-setup.exe`. The installer has no Authenticode signature and targets the current user. Windows requires Microsoft Edge WebView2 Evergreen. The installer can bootstrap the runtime with Internet access. Rust, npm, C++ build tools and the CUDA development toolkit are unnecessary at runtime.

Quit MyMFC from the tray before running setup. On a first install choose an application folder separate from your profile. The Start menu shortcut is included. Interactive setup selects Mining components by default. Clear it for wallet-only use. The desktop shortcut is opt-in. Silent updates skip the optional download. The latter uses Windows PowerShell to download and verify the pinned package. If the download fails, retry or keep the wallet-only installation. Run the installer again to add the components. Launch after setup is opt-in.

Run a newer setup to upgrade the installed copy in place. Windows Settings → Apps → Installed apps → MyMFC removes the installed application and its shortcuts. The installer leaves source builds and project shortcuts alone. Keep an encrypted wallet backup before upgrading or changing computers.

Mining is off at launch. Network statistics work without an address or mining binaries. For NVIDIA monitoring install a compatible NVIDIA Windows driver with nvidia-smi. Never disable Windows security to run the application.

1. Choose Mining components in setup. Alternatively, in PowerShell from the project directory, run `.\scripts\install-components.ps1` once if the components are missing. It downloads the pinned MFC Miner Windows archive, verifies SHA-256, extracts only the three required files and never launches them. Already verified files are reused.
2. Save the public Mainnet mfcx payout address in Settings. Choose CPU, GPU or Hybrid and your devices in Mining setup. Temperature, refresh and tray preferences save immediately there. The address is looked up on mf.life. Confirm it belongs to your external wallet. The checksum cannot establish ownership. No seed, wallet password or private key is needed.
3. For CUDA, choose a manual load (default 50%) or set both local start times and loads under Mining setup → GPU schedule. Check Use schedule and click Apply schedule. To return to the saved manual load, uncheck it and apply. This only changes the duty cycle during an existing session. The temperature limit (default 82 °C) applies only to GPU mining. CPU mode uses the node directly with the saved thread count. Choose Start mining only when you intend to run the selected workers. The first sync needs time, network bandwidth and disk space. Watch the console and local node progress. A public Mainnet reference must be available.
4. Stop mining ends the session. Emergency stop in the sidebar or tray terminates the managed job. Closing the window exits by default. If you enable tray mode, minimizing or closing hides the window and an active session continues. Left-click the tray icon to return. Hover for status and rate. Right-click to start with saved settings, stop, open the console or quit.

Data lives in `%LOCALAPPDATA%\com.fraille.mymfc`. The node database is separate from history.sqlite. Uninstalling the app preserves user data and optional helpers there. Treat node-data as private. Only one instance may use the profile.

## Build Windows from source

Use x64 PowerShell in the repository root. Windows App Installer provides winget.

```powershell
.\scripts\setup-windows.ps1 -CheckOnly
.\scripts\setup-windows.ps1
npm run tauri dev
# Close the development instance before launching another build.
npm run tauri build
```

Setup checks MSVC, SDK, WebView2, Git, Node, npm and the stable Rust MSVC toolchain. By default it installs missing prerequisites with winget and prepares locked dependencies. Use `-WithComponents` to opt into the separate upstream download. A new shell may be needed for PATH updates. When winget or UAC requires manual action, use [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), choose Desktop development with C++ and a Windows 11 SDK, install [Rustup](https://rustup.rs/) and a current [Node LTS](https://nodejs.org/), then rerun the check. No driver is changed by setup.

The Vite page alone has no native bridge. Run the Tauri command for the actual app. See [mining parity](FUNCTIONAL_PARITY.md), [testing](TESTING.md), [security](SECURITY.md), [research](RESEARCH.md), [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md) and [notices](../THIRD_PARTY_NOTICES.md).
