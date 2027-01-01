# Windows mining parity

Initial audit and subsequent implementation checked on dev against [Windows 1.10.2](https://github.com/TheHmmka/MFCMiner/tree/v1.10.2-windows). GitHub release and remote tag review found no newer Windows build. See [research](RESEARCH.md) for provenance, exact hashes and API contracts. Reference paths below are relative to that tag. MyMFC Rust paths are under src-tauri/src and UI files under src. P0 covers the engine and safety, P1 operating controls and packaging. Verification of an isolated behavior does not certify a live session.

| Feature | Reference | MyMFC status after changes | Files | Priority | Gap and verification |
|---|---|---|---|---|---|
| Native node and persistent chain | Yes | Implemented but unverified | mining.rs | P0 | Confirm reused node-data and catch-up after restart |
| CUDA and GPU selection | Yes, CUDA | Implemented but unverified | mining.rs, platform.rs, main.tsx | P0 | UUID selection and sensor guards implemented. RTX 4060 Ti validation passed separately. Check real rate and multi-device selection |
| CPU mode and threads | Yes | Implemented but unverified | mining.rs, main.rs, storage.rs, main.tsx | P0 | CPU mode added. Gate, rate output and command construction tested offline. Confirm on hardware |
| Start, stop, restart and duplicate guard | Yes | Partially implemented | main.rs, mining.rs, platform.rs | P0 | Fake worker failure, job cleanup and duplicate rejection passed. Verify restart and bounded quit in Windows |
| Local RPC, sync status and progress | Yes | Partially implemented | mining.rs, sync.ts, Overview.tsx | P0 | Loss of peers and verification tested. Existing node TCP listeners were loopback only. Verify catch-up with new build |
| Device detection and thermal stop | CUDA, MyMFC adds protection | Partially implemented | platform.rs, main.rs | P0 | Sensor discovery, unavailable readings and CPU UI without GPU tested. Verify live thermal shutdown with a simulator |
| Manual GPU duty cycle | Yes | Implemented but unverified | mining.rs, main.tsx | P1 | All four gate file values tested. Verify live CUDA changes |
| Local schedule | Yes, fixed 100% night | Implemented and verified | schedule.rs, main.rs, main.tsx, storage.rs | P1 | Both loads, manual mode, local boundaries, midnight, invalid times and persistence tested offline. Hardware response pending |
| Rate, status, local blocks, console | Yes | Partially implemented | mining.rs, data.ts, main.tsx | P1 | CPU and CUDA samples, imported blocks, expiry and refresh tested. Verify actual mined event |
| Address entry, change, save, copy and Explorer | Yes, payout identity | Partially implemented | network.rs, storage.rs, main.rs, main.tsx | P0 | Canonical vectors, storage and Explorer dispatch checked. Native clipboard and browser handoff pending |
| Public balance and refresh | Yes | Implemented and verified | network.rs, data.ts | P1 | Public fixture and previous read-only API check. Recheck stale/error path |
| Tray | Yes | Partially implemented | main.rs | P1 | Status, start, regular stop, minimize and console navigation added. Menu state and simulated navigation passed. Verify shell interactions |
| Integrity, pinned binaries, no payout diversion | Yes | Partially implemented | platform.rs, mining.rs, scripts/install-components.ps1 | P0 | Installed hashes and sole payout argument checked. No independent binary rebuild |
| Windows installer | Yes | Partially implemented | tauri.conf.json, scripts | P1 | NSIS build and SHA-256 manifest. Clean install pending |
| Integrated wallet, keys and signing | Wallet functions in reference | Intentionally excluded | network.rs | None | Public address only. Reject secret input |

## Source audit

Sources/Windows/App/Program.cs implements the tray, local day/night selection and discrete GPU levels. Sources/Session/miner_session.py uses system_health, chain_getHeader and system_syncState, passes --validator, --pow-payout-account and --pow-mining-threads and controls workers through MFCOIN_MINING_GATE. ThirdParty/mfcoin-2.patch starts gated CPU threads paused, clamps the count to the CLI maximum and emits MFC_HASHRATE threads=N hps=N every five seconds. ThirdParty/mfcoin-cuda-windows.patch implements a kernel time proportional sleep for 25/50/75/100. This is a workload setting, independent of clocks, watts and measured utilization. See docs/BUILD-WINDOWS.md, Scripts/build-windows.ps1 and LICENSE in the reference. No upstream UI or wallet code is needed.

## Changes since initial audit

CPU mining and scheduling were missing. Tray support originally exposed show, emergency stop and quit. Added these controls incrementally with no changes to the PoW implementation or existing chain location. Retained the existing public address flow and network pages. The pinned three-file component set is required even in CPU mode. CPU mode never launches the CUDA helper. This milestone excludes the reference wallet, signing, unrelated features and alternate platforms.

Recorded tests are in [testing](TESTING.md). The core functions are present but full Windows parity remains unverified until the clean installation and authorized end-to-end tests pass.
