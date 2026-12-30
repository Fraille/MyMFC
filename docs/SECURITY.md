# Security and controls

## Desktop notifications

Windows delivery uses the current user's MyMFC AppUserModelId and a local toast. On Linux the session notification daemon receives the same typed messages via D-Bus. The WebView can request a fixed test message and change preferences. It cannot submit notification text or actions. No address, transaction hash, user label, log message or key is included. The desktop may retain alerts after the app closes or show them on the lock screen. Hiding amounts applies to future notifications only. Incoming monitoring is opt-in and periodically queries mf.life for all public local and watch-only wallet addresses, even when locked. This may link those addresses to the same IP. Outgoing monitoring reuses read-only receipt reconciliation. Neither task needs a password or unlocks keys.

## Wallet process boundary in 0.5.1

Production starts the current executable in a one-request worker mode before Tauri initialization. The parent uses private standard I/O pipes, clears the child environment and limits requests and responses to 16 KiB. No listener, secret command-line arguments or plaintext temporary files are needed. An unsuccessful child exit, invalid reply or 30-second timeout fails the operation. There is no production fallback to in-process signing.

The child handles generation, derivation, local encryption, password checks and rotation, encrypted backup conversion and signing. It receives encrypted records instead of database paths. The parent owns SQLite transactions, native dialogs, review and expiry checks, backup files and RPC submission. The signing request accepts structured native payment fields. The worker builds the pinned Mainnet payload. The parent verifies the signature against its own payload and sender before submission. The worker does not independently verify UI consent or chain state.

This separates derived keys and decrypted stored entropy from the main process memory. The worker runs as the same OS user without an AppContainer sandbox. A compromised parent can still see passwords and recovery words entered or generated in the UI and can control worker requests. Local administrators, malware and a replaced executable remain outside this boundary. Do not treat IPC as a hardware wallet or independent trusted display.

## Wallet view lock and capture protection

By default, the first visit to Wallet after startup opens the first local account for viewing. Anyone with access to the desktop can restart MyMFC to view that account even after Lock now. Enable Require wallet password on startup to require the Rust password check on first access. Subsequent visits after leaving Wallet, account changes, manual locking and privacy mode require verification in the same session. Successful verification grants only a temporary UI view for the selected address. No signing session is created. The main wallet view resets on lock, including forms, password inputs and pending review components. It does not cancel already submitted transactions or stop mining. Local address selectors, payout settings, activity visible elsewhere and watch-only accounts are public data. The view lock does not defend against code running inside the WebView or a user who controls the OS.

Settings → Wallet security → Lock wallet on minimize is off by default. The startup and inactivity options are independent and also off by default. Only preferences are persisted for view access. The WebView can retain the visible address in memory across a hide. When enabled, inactivity locking counts time hidden and accepts 1 to 1440 whole minutes. Sensitive form and transfer review timeouts are independent. If preference storage is unavailable, the app requires a password at startup and enables both minimize and five-minute idle locking. On minimize or close to tray Rust also advances an epoch in the periodic snapshot to invalidate reviews and reset forms regardless of this preference. The native fallback takes effect when the UI receives that snapshot. The Windows adapter requests WDA_EXCLUDEFROMCAPTURE on the main HWND before rendering Wallet, then requests WDA_NONE on departure. See [Microsoft's limits](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity). This is best effort and does not extend to separate OS dialogs.

On Ubuntu and macOS the WebView covers the wallet and its details panel on loss of focus. It resets the view, including unsaved recovery words and transfer forms. A native backup picker or transfer confirmation can itself cause focus loss. During these operations the cover stays in place and the dialog can finish. If the window remains unfocused after the operation, the view locks if Lock wallet on minimize is enabled. Neither the cover nor privacy mode prevents a screenshot while information is visible. Apple describes [NSWindow.SharingType.none](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum/none) as a legacy setting. Never rely on capture exclusion for recovery words.

## Unix database access

After obtaining the instance lock and before opening SQLite, MyMFC checks wallet-v1.sqlite and history.sqlite together with their journal, WAL and shared memory files. It restricts older owner-controlled files with group or other permissions to mode 0600 through a checked file descriptor. New databases are created exclusively with mode 0600. Opens check ownership, file type and link count, reject symbolic links and use SQLITE_OPEN_NOFOLLOW. The app rejects unsafe files instead of deleting or replacing them. The private profile directory and restrictive umask remain required. These controls do not isolate the app from processes running as the same user.

## Encrypted backup format v1

The Rust backend requests a native Windows, GTK or AppKit file picker. The WebView does not choose arbitrary paths or receive file contents. Export checks the selected account password, then encrypts the wallet entropy with a separate password. It creates a new file exclusively, flushes, reads back and verifies the derived address. A failed write may leave an incomplete file. Never rely on a copy that failed verification.

The binary layout is the ASCII header `MyMFC:backup:mainnet:sr25519:v1` followed by one LF byte, a fresh 16-byte salt, a fresh 24-byte nonce and XChaCha20-Poly1305 ciphertext including the 16-byte tag. The complete header with LF is the associated data. Password bytes are UTF-8 without normalization. Key derivation uses the same fixed Argon2id parameters as the local vault. Entropy is 16, 20, 24, 28 or 32 bytes. File size reveals entropy length. The address is derived after authentication. The native desktop may record filenames and recently opened locations.

The selection token references a bounded encrypted snapshot in memory for up to five minutes of use. It is scoped to the window epoch. Choosing another file, cancelling, leaving the form or hiding the app invalidates the selection. Restore checks the session and revocable token again immediately before commit. Failure rolls back the new account. The password field remains populated during preview for the final check. Cancel or leave the form to clear it. Restore consumes the token, authenticates again and checks the exact previewed address. The database transaction inserts a fresh local record and verifies it before commit. Duplicate accounts are rejected. Existing copies remain usable with their own backup passwords.

## Local password changes in 0.5.1

Local passwords must contain 8 to 256 Unicode scalar values. Portable backup passwords require 12 to 256. Whitespace alone is rejected. Existing records need no migration.

The current password must unlock the selected record. An immediate SQLite transaction writes the same account entropy with a fresh salt, nonce and key, then verifies the replacement against the selected address before commit. Failure rolls back the replacement. This does not revoke the recovery phrase, wipe old file copies or change any previous backup. Wallet nicknames are local plaintext WebView preferences keyed by public addresses. Do not store private information in a nickname. Privacy mode hides the display only.

## Local accounts in 0.5.0

The dedicated local-account form and Rust IPC temporarily handle plaintext phrases and passwords. The WebView, OS and local machine must be trusted. JavaScript strings, IPC buffers, crash dumps, clipboard contents and process memory cannot be guaranteed to be erased. There is no decrypted key export or general signing command. Native transfers require a one-use review and local password. No decrypted session is retained by the application. Do not use funded accounts during development.

The separate wallet-v1.sqlite file stores the public address, format version, 16-byte random salt, 24-byte random nonce and authenticated ciphertext of the BIP39 entropy. Argon2id v19 uses 64 MiB, three iterations and one lane to derive a 32-byte encryption key. XChaCha20-Poly1305 authenticates the wallet format, network, account type and address. The password check decrypts locally and re-derives the address. Duplicate addresses cannot replace existing records. The password does not protect an exposed recovery phrase. Keep the offline recovery phrase independent of the PC.

Debug builds use a development subdirectory for app data and share the instance lock with packaged builds. This separates the development server from the packaged profile during normal use. It is not an OS sandbox. Never import a production phrase into a development build.

## Contacts and MAX in 0.6.0

Contact names and public addresses are stored in plaintext in a separate table in wallet-v1.sqlite. They are shared across accounts and accessible with a watch-only view. A saved name cannot prove ownership. The full recipient is shown at review and in the native confirmation. Mining payouts are independent.

MAX uses the same pinned chain and runtime as review. It checks the amount encoding widths from largest to smallest and re-queries the fee for the selected amount at the same block. The calculation creates no usable review token. The estimate can become stale and does not cap fees. Normal review and confirmation remain required.

## Native transfers

Each review is bound to the current window epoch. Its token can be claimed once and remains revocable during confirmation. Leaving the review revokes that token. Hiding or minimizing the window changes the epoch. Rust rechecks the token, epoch and shutdown state around native confirmation, before signing and before recording the submission intent. A lock cannot retract a transfer already submitted.

Rust connects to wss://mf.life/mainnet-ws and checks the Mainnet genesis, runtime 125, transaction version 1 and the SHA-256 digest of the v14 metadata. Unknown layouts stop transfer review. The call is balances.transferKeepAlive with a 64-block mortal era and no tip. The RPC receives the proposed transfer with a dummy signature for payment_queryInfo. The estimate is not an on-chain fee cap. The one-use review token expires after two minutes. Leaving review requests token revocation. Confirmation requires a focused main window and a native Windows prompt that defaults to No. The Rust backend constructs this prompt from the one-use quote. See the [security review](WALLET-AUDIT.md) for limitations. After approval the app recomputes the quote, unlocks only the sender, checks the signature locally and stores the transaction hash before submitting once. No automatic retry is made.

The wallet database stores public receipts including both addresses, amount, fee estimate and status. A pending row blocks another outgoing transaction from that account. While a local account is open, pending transfers are checked against finalized RPC block extrinsics and the Explorer result at the matching block hash and index. Trust depends on the RPC, Explorer, Windows and the application. This is not independent consensus verification. A network outage or indexing delay can postpone status updates.

## Mining and watch list

Mining is opt-in for each session. No automatic restart after app relaunch. Only an explicit Restart request queues another session. One instance owns the SQLite file. Closing normally exits unless the user explicitly selects tray mode.

The setup script verifies the upstream ZIP and three pinned files. The supervisor rechecks SHA-256 before execution and retains read locks on the files. The upstream binaries and local build are unsigned. Checksums prove equality with the pinned files and cannot establish that upstream code or the release account is trustworthy. Do not run in a directory writable by other users. Local administrators and malware acting as the current user are outside this protection model.

Worker command arguments are built as arrays in Rust. No arbitrary execution plugin or shell permissions are granted to the webview. CSP limits script and network origins. Only two external destinations are exposed through a fixed Rust command. Public requests go to mf.life. The site sees the IP address and any configured payout address. Network monitoring starts when the application opens. There is no application telemetry or fee.

A Windows job attaches suspended workers before execution. Emergency stop uses job termination. Closing the final handle kills remaining workers, including on app crashes. Normal Stop closes all load gates, stops all CUDA helpers and attempts a console interrupt for the node, with forced termination as a fallback. Abrupt shutdown can require node database recovery. Restart never runs concurrently with the previous session.

The watch-only wallet stores public addresses in SQLite. Adding one does not establish ownership. Never supply a seed to the watch list. The experimental local account flow is for empty test accounts only. The Wallet tab queries the selected address through the fixed Explorer route. Removing it from the list does not erase previous payout records or clear process memory. Privacy mode hides the view and cannot revoke prior network requests. The node generates its own libp2p network identity on first use. Its private file remains in node-data. Key generation output is discarded. Console lines are truncated and screened, but may include public peer IDs, paths and network details. Do not share logs indiscriminately.

Only a GPU with an available temperature reading may run. A missing reading or a reading at or above the configured threshold requests emergency stop. A stale monitor or lost CUDA output also fails the session. The 82 °C default is a conservative application choice, not a vendor rating. Polling cannot guarantee prevention of hardware damage. No clock, fan, voltage, driver or power-limit changes are made.

CPU mode has no application-level temperature cutoff. It runs only the verified node with the configured number of mining threads. Hybrid also lacks CPU temperature protection. If a selected GPU reaches the safety threshold or loses temperature readings, the whole session stops. Switching devices or changing the payout requires stopping the session. Windows local-time scheduling only adjusts CUDA duty cycle. Quit blocks starts, requests normal stop and allows up to 20 seconds for cleanup before terminating the job.

## Desktop updates

Only canonical vX.Y.Z and vX.Y.Z-dev.N tags are eligible. GitHub discovery and notifications do not authenticate a release. Linux and macOS build asset URLs from the fixed repository, validated tag and target. Downloads use HTTPS with restricted redirects, a 128 MiB package limit and a 4 KiB signature limit. The Tauri public key in the base configuration authenticates the package bytes and the trusted comment containing the exact filename and version. Checks run again before confirmation. An invalid, missing or older package cannot be installed through the updater.

The default native answer is Cancel. Update handoff requires the focused main window, idle mining, exclusive access to wallet and transfer operations and no pending payments. MyMFC writes the verified bytes in a private temporary directory only after approval. If the desktop opens the file, the directory remains for the system installer and subsequent OS temporary-file cleanup. MyMFC never requests an administrator password. OS package authorization and Apple notarization are separate from the project signature.
