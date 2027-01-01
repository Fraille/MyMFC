# MyMFC engineering rules

- Communicate with the owner in Russian. Keep UI, documentation and code in English.
- Target Windows 11 x64, Tauri 2, Rust and strict TypeScript. Keep platform work behind Rust modules.
- No automatic mining. Never launch the mining node, CUDA helper, live mining or hardware tests without explicit authorization for that test. Use fake process adapters, local fixtures and benign OS processes in tests.
- Accept only a canonical public Mainnet payout address. Wallet 0.5.0 supports public watch lists and experimental encrypted local accounts. Never use live keys in tests, log secrets, add telemetry or authorize transfers on behalf of the owner.
- Use integer base units and validated response schemas. Keep stale data visibly distinct from fresh data.
- Check upstream source, provenance and licenses before changing pins. Keep both hash lists synchronized. Never suppress security controls.
- Keep lockfiles and the documentation current. Run the checks in docs/TESTING.md. Avoid editing generated targets. Never commit node data, wallet data, downloaded helpers or build outputs.
- Publish only GitHub pre-releases until the owner requests a stable release. Keep one active local build under src-tauri/target/release.
