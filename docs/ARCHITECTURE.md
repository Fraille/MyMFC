# Architecture

The React view owns navigation and presentation. src/data.ts polls narrow Tauri commands, caches by topic and address and backs off after failures. src/panels.tsx contains shared panels. src/Trend.tsx lazy-loads Recharts. The sidebar displays the owner-supplied PNG at src/assets/mymfc.png through a CSS crop. The window and tray use the compact bracket mark in src/mark.svg. The clickable By Fraille line uses Press Start 2P only for the brand. Inter and JetBrains Mono are bundled locally alongside it.

src/Overview.tsx chooses content from the existing supervisor state. src/sync.ts measures height changes over a rolling 30-second window after five seconds of observation. Loss of peers, height rollback, long polling gaps and session changes discard the estimate. Ten seconds without progress suppresses the ETA. This estimate excludes final network verification and worker startup. Graphs use minute samples and leave gaps for missing minutes. No new RPC methods or persistence are needed.

Rust owns the trust boundary.

- main.rs registers the commands, one instance lock, shared state, tray and monitor. The frontend cannot specify executable paths, shell commands or network URLs.
- mining.rs supervises one user-started session. A Windows job owns worker processes. Separate pipe readers coalesce hashrate and block observations into bounded live state. Only the supervisor opens the load gate. Restart is serialized with cleanup and is cancelled by emergency stop.
- recovery.rs limits retries to typed transient failures. The supervisor watches local RPC availability (60 seconds), a fixed local height more than six blocks behind with peers (300 seconds), and missing or zero hashrate while work is enabled (45 seconds). No peers or an unavailable public reference alone never consume attempts. Each attempt closes the previous gate and job, rechecks sensors and component integrity and reuses the same session ID and node data. Only a new explicit session resets the retry budget.
- schedule.rs evaluates minutes since local midnight using Windows GetLocalTime at each control iteration. No timer starts a session. CPU mode always selects the configured thread count. GPU and Hybrid start one helper per selected GPU.
- platform.rs owns Windows jobs, executable verification, shutdown and sensor discovery. Replace this boundary to add a different operating system. The Node RPC client and Worker and Control interfaces stay independent of React.
- network.rs validates Mainnet JSON, Bech32m v0 addresses and integer amounts. Account information is requested only for a saved public address. Only fixed HTTPS routes and local RPC are used.
- storage.rs migrates SQLite using user_version. Version 1 stores settings, sessions and combined GPU/hashrate samples. A separate mining_preferences table stores CPU mode, thread count and the GPU schedule in the same transaction as the original six-field settings. The previous build ignores this table. CPU sessions use the existing device label column and null GPU sample fields. Version 2 records unique matched deposits by public address and payout height. A SQLite trigger checkpoints the recorded block count in the observation transaction. Opening the database marks unfinished sessions Interrupted without resuming workers. Sample retention is seven days. Session and payout retention is 365 days. Pruning runs at startup and session creation. History provides one-minute means for the last 24 hours and at most 200 recent sessions or payouts. Timestamps are Unix UTC seconds or Explorer ISO strings. The view formats local time.

The UI polls local state each second, GPU sensors update approximately every two seconds, samples persist every five seconds during a session. Mainnet refresh defaults to 30 seconds. Wallet requests run every minute. Analytics are cached for five minutes. HTTP timeouts are 8 seconds for general data, 30 for analytics and 2 per local RPC request. Logs are memory-only.

## Adaptive GPU workload

The supervisor reads the current schedule and Smart Mining policy together. Only the GPU path with an enabled policy queries the last input timestamp through platform.rs. smart.rs combines the base value with an activity ceiling and a temperature ceiling. The latter steps down at the configured threshold and steps up once the reading is at least 3 °C below it. Thermal changes are spaced by 15 seconds. The hard temperature check and device verification run independently. Only the resulting duty cycle enters the existing gate and rate filter.

The smart_policy table stores a single validated preference record alongside the original settings transaction. An absent row keeps adaptation disabled. Idle timestamps stay out of storage, logs and IPC.

## Local calendar

Config.week holds an enabled flag and seven nullable rules ordered Monday through Sunday. The supervisor and snapshot call the same base load selector. Windows local day zero maps to Sunday. A disabled daily schedule bypasses the week. In weekly mode a missing rule inherits the daily settings and a disabled override uses manual load. The weekly_schedule row is saved in the settings transaction. Older profiles open with weekly mode disabled. Older builds ignore this table and use the daily schedule.

## Hybrid sessions

The existing CPU-only flag and primary GPU UUID stay in the legacy preferences. The device_settings row holds the hybrid flag, additional GPU UUIDs and individual duty-cycle ceilings. UUID selection is independent of enumeration order. Device changes require a stopped session. Only GPU ceilings, load, schedule and Smart Mining may change during a run.

The node and CUDA clients share a loopback endpoint, payout and Windows job. CPU is the first worker when enabled. Each GPU is bound to one UUID and has its own gate, Smart Mining controller and rate deadline. Pipe readers check both PID and session generation. Only node messages increment blocks. Individual readings must match the requested load and be younger than 12 seconds. A group with missing or zero rates has no total. Worker averages, peak GPU temperatures and session totals are updated in the same SQLite transaction. The worker_stats table cascades on session deletion. Older histories have no device breakdown.
