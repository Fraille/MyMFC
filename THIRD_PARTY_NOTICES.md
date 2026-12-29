# MyMFC by Fraille

MyMFC is an independent third-party desktop application for MFCoin 2.0. No affiliation or endorsement is implied.

Optional mining components

- Optional Apple Silicon components from [MFC Miner v1.9.4](https://github.com/TheHmmka/MFCMiner/releases/tag/v1.9.4) (MIT, copyright (c) 2026 TheHmmka). The build preserves the upstream ARM64 node and [MFCMetalMiner](https://github.com/TheHmmka/MFCMiner/blob/973746b69951a299cad9d644ebc0c25571e730da/Sources/Metal/MetalMiner.swift) signatures. [MFCoin 0.2.2](https://github.com/PavelMuntyan/mfcoin-2/tree/e46c69103086f73fcb1441906a3e1ed4dd6e7fe7) (Unlicense) includes the [CPU control patch](https://github.com/TheHmmka/MFCMiner/blob/973746b69951a299cad9d644ebc0c25571e730da/ThirdParty/mfcoin-2.patch). The app includes the Mainnet specification and original notices. The Metal helper uses the system Swift libraries. MyMFC does not package CPython.
- The macOS build includes the [GPU temperature reader](https://github.com/TheHmmka/MFCMiner/tree/973746b69951a299cad9d644ebc0c25571e730da/Sources/App) from the same release (MIT, copyright (c) 2026 TheHmmka). The local copy in src-tauri/src/platform/unix/smc uses kIOMainPortDefault in place of the deprecated kIOMasterPortDefault. See the [license](src-tauri/src/platform/unix/smc/LICENSE).
- Optional Ubuntu components from https://github.com/TheHmmka/MFCMiner/releases/tag/v1.10.2-linux-preview (MIT, copyright (c) 2026 TheHmmka). MFCoin node fe62999030d7a2316e1bbd1b63d524fa2955ba4e (Unlicense), CUDA source 3375c2fe488b58ddf182bae7a3a461c165049d88. The companion package includes upstream licenses and build notes.
- MFC Miner v1.10.2-windows, copyright (c) 2026 TheHmmka, MIT. https://github.com/TheHmmka/MFCMiner/tree/2664720518e30502e306f61866bb30e31b96a2fa
- MFCoin 2.0, Unlicense. Node source https://github.com/PavelMuntyan/mfcoin-2/tree/fe62999030d7a2316e1bbd1b63d524fa2955ba4e and CUDA source https://github.com/PavelMuntyan/mfcoin-2/tree/3375c2fe488b58ddf182bae7a3a461c165049d88
- The optional Windows archive is fetched separately from upstream. MyMFC uses only two helpers and the Mainnet chain spec. No third-party wallet, Python runtime, .NET application, driver or CUDA toolkit is redistributed by the installer. The upstream MIT and Unlicense texts are in docs/licenses/MFCMiner.txt and MFCoin.txt.

Desktop application

The included dependency inventory covers the build target Cargo graph and installed production npm packages. See docs/licenses/dependencies.txt on Windows or the generated docs/licenses/dependencies-linux.txt on Linux for package versions and notice texts. Refresh with node scripts/notices.mjs after a dependency change. Some listed packages are build-only. Rust packages are available at https://crates.io and JavaScript packages at https://www.npmjs.com under their respective names and versions. Source for the unmodified MPL components is available from the corresponding crates, including https://crates.io/crates/selectors/0.41.0.

The MIT notice for dlopen2 and dlopen2_derive comes from https://github.com/OpenByteDev/dlopen2/blob/cc80e4a0a90d499b677fdf7743699b4b3a43a989/LICENSE.

Before public redistribution, review all notices against the actual binaries, including the WebView2 distribution terms. The NVIDIA driver and WebView2 runtime are separate system components.
