# Security and controls

Mining is opt-in for each session. No automatic restart after app relaunch. Only an explicit Restart request queues another session. One instance owns the SQLite file. Closing normally exits unless the user explicitly selects tray mode.

The setup script verifies the upstream ZIP and three pinned files. The supervisor rechecks SHA-256 before execution and retains read locks on the files. The upstream binaries and local build are unsigned. Checksums prove equality with the pinned files and cannot establish that upstream code or the release account is trustworthy. Do not run in a directory writable by other users. Local administrators and malware acting as the current user are outside this protection model.

Worker command arguments are built as arrays in Rust. No arbitrary execution plugin or shell permissions are granted to the webview. CSP limits script and network origins. Only two external destinations are exposed through a fixed Rust command. Public requests go to mf.life. The site sees the IP address and any configured payout address. Network monitoring starts when the application opens. There is no application telemetry or fee.

A Windows job attaches suspended workers before execution. Emergency stop uses job termination. Closing the final handle kills remaining workers, including on app crashes. Normal Stop closes all load gates, stops all CUDA helpers and attempts a console interrupt for the node, with forced termination as a fallback. Abrupt shutdown can require node database recovery. Restart never runs concurrently with the previous session.

No wallet material belongs in this application. The node generates its own libp2p network identity on first use. Its private file remains in node-data. Key generation output is discarded. Console lines are truncated and screened, but may include public peer IDs, paths and network details. Do not share logs indiscriminately.

Only a GPU with an available temperature reading may run. A missing reading or a reading at or above the configured threshold requests emergency stop. A stale monitor or lost CUDA output also fails the session. The 82 °C default is a conservative application choice, not a vendor rating. Polling cannot guarantee prevention of hardware damage. No clock, fan, voltage, driver or power-limit changes are made.

CPU mode has no application-level temperature cutoff. It runs only the verified node with the configured number of mining threads. Hybrid also lacks CPU temperature protection. If a selected GPU reaches the safety threshold or loses temperature readings, the whole session stops. Switching devices or changing the payout requires stopping the session. Windows local-time scheduling only adjusts CUDA duty cycle. Quit blocks starts, requests normal stop and allows up to 20 seconds for cleanup before terminating the job.
