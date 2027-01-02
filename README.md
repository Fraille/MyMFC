<div align="center">

<img src="src-tauri/icons/icon.png" alt="MyMFC" width="112" height="112" />

<h1>MyMFC</h1>

<p>
  <strong>The All-in-One Desktop App for MFCoin 2.0</strong><br />
  Manage your wallet, mine MFC, and explore the network in one place.<br />
  Independently developed by <a href="https://fraille.com">Fraille</a> for Windows 11 x64, Ubuntu amd64, and Apple Silicon.
</p>

<p>
  <a href="https://github.com/Fraille/MyMFC/releases"><img src="https://img.shields.io/github/v/release/Fraille/MyMFC?style=flat-square&label=stable&color=2fe0e8&labelColor=111318" alt="Stable channel release" /></a>
  <a href="#download"><img src="https://img.shields.io/badge/platforms-Windows%2011%20%7C%20Ubuntu%20%7C%20macOS%20ARM64-111318?style=flat-square&labelColor=1c2128" alt="Platforms" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2fe0e8?style=flat-square&labelColor=111318" alt="License: MIT" /></a>
  <a href="https://fraille.com/feedback/mymfc"><img src="https://img.shields.io/badge/feedback-fraille.com-111318?style=flat-square&labelColor=1c2128" alt="Feedback" /></a>
</p>

<p>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-111318?style=for-the-badge&logo=rust&logoColor=DEA584" alt="Rust" /></a>
  <a href="https://www.typescriptlang.org/"><img src="https://img.shields.io/badge/TypeScript-111318?style=for-the-badge&logo=typescript&logoColor=3178C6" alt="TypeScript" /></a>
  <a href="https://v2.tauri.app/"><img src="https://img.shields.io/badge/Tauri%202-111318?style=for-the-badge&logo=tauri&logoColor=24C8D8" alt="Tauri 2" /></a>
  <a href="https://react.dev/"><img src="https://img.shields.io/badge/React-111318?style=for-the-badge&logo=react&logoColor=61DAFB" alt="React" /></a>
  <a href="https://vite.dev/"><img src="https://img.shields.io/badge/Vite-111318?style=for-the-badge&logo=vite&logoColor=646CFF" alt="Vite" /></a>
  <a href="https://tailwindcss.com/"><img src="https://img.shields.io/badge/Tailwind%20CSS-111318?style=for-the-badge&logo=tailwindcss&logoColor=06B6D4" alt="Tailwind CSS" /></a>
  <a href="https://www.sqlite.org/"><img src="https://img.shields.io/badge/SQLite-111318?style=for-the-badge&logo=sqlite&logoColor=2fe0e8" alt="SQLite" /></a>
</p>

<p>
  <a href="#features">Features</a> ·
  <a href="#download">Download</a> ·
  <a href="#build-from-source">Build from Source</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#license">License</a>
</p>

</div>

---

> [!WARNING]
> **Windows and Ubuntu miners using MyMFC 1.0.0 Beta must upgrade before Mainnet block #632,700.** At the [ASERT transition](https://mf.life/alerts/#mainnet-asert-title), the old 1.10.2 mining components will follow an incompatible chain. Mining may appear to continue, but those blocks will no longer earn Mainnet rewards.
>
> Stop mining and [install MyMFC 1.0.1 Beta](https://github.com/Fraille/MyMFC/releases/tag/v1.0.1-dev.1) or newer. On Windows, update the mining components through Setup. On Ubuntu, also install the separate [mymfc-mining 1.10.4 package](https://github.com/Fraille/MyMFC/releases/download/v1.0.1-dev.1/mymfc-mining_1.10.4-1_amd64.deb). Open **Settings → Mining components → Verify files** and confirm verification succeeds before resuming. If the old node ran past activation and cannot sync, see the official recovery instructions linked above.
>
> Wallet-only users need no action for ASERT. MyMFC 1.0.0 Beta on Apple Silicon already includes compatible node 0.2.2.

> [!NOTE]
> MyMFC is currently in early development, so occasional bugs and rough edges are expected. For experimental local wallets, please use test accounts while independent security review is pending. Feedback and bug reports are welcome via [GitHub Issues](https://github.com/Fraille/MyMFC/issues) or [fraille.com/feedback/mymfc](https://fraille.com/feedback/mymfc).

## Features

- **Encrypted Wallet** — Local Sr25519 accounts (12-word BIP39 creation and restore), watch-only addresses, local QR codes, contacts, native MFC Mainnet transfers with OS-native confirmation dialogs, and password-encrypted `.mymfc` backups. Key operations run inside an isolated short-lived worker process.
- **Managed Mining** — Opt-in CPU, NVIDIA CUDA (Windows/Ubuntu), Apple Metal (macOS ARM64), and Hybrid modes with temperature safety limits, weekly GPU schedules, adaptive Smart Mining profiles, and bounded automatic recovery. Mining is always off at launch.
- **Analytics & Network Explorer** — Live Mainnet overview, miners, blocks, session comparisons, power and efficiency charts (W / Wh / MH/J), difficulty history, and CSV export.
- **Customizable Desktop UX** — Choose visible sections and start page on first launch or in Settings, privacy mode toggle, optional tray / menu bar controls, desktop notifications, and signed in-app updates.

## Download

| Platform | Installer | Notes |
| --- | --- | --- |
| **Windows x64** | [Download `.exe`](https://fraille.github.io/MyMFC/windows/) | Current-user installer for Windows 11 x64 (optional mining components; requires WebView2) |
| **macOS Apple Silicon** | [Download `.dmg`](https://fraille.github.io/MyMFC/macos/) | Includes verified ARM64 helpers (ad hoc signed, not Apple-notarized); see [macOS guide](docs/MACOS.md) |
| **Linux Ubuntu x64** | [Download `.deb`](https://fraille.github.io/MyMFC/linux/) | Standalone desktop package for Ubuntu 26.04 amd64; see [Ubuntu guide](docs/LINUX.md) for optional mining package |

Permanent download links redirect to the latest versioned installers on [GitHub Releases](https://github.com/Fraille/MyMFC/releases) alongside signed `.sig` packages. You can also grab commit-level CI artifacts from [MyMFC desktop builds](https://github.com/Fraille/MyMFC/actions/workflows/desktop.yml) or update in-app via **Settings → Updates**.

### If Windows or macOS blocks installation

MyMFC remains in **Beta**. The **Stable** channel is the default for regular updates. Choose **Settings → Updates → Preview** to also receive experimental builds and release candidates.

Installers are not yet signed with a Windows Authenticode certificate or notarized by Apple, so your OS may show a security prompt on first launch. Only proceed with installers downloaded directly from the official links above, and do not disable system-wide security protections.

- **Windows (SmartScreen — *"Windows protected your PC"*)**:
  1. Click **More info**.
  2. Click **Run anyway** to launch the installer.
  *(If your browser flags the download, open its Downloads menu and choose **Keep** → **Keep anyway**.)*
- **macOS (Gatekeeper — *"Apple could not verify 'MyMFC'"*)**:
  1. Open the `.dmg`, drag **MyMFC** to **Applications**, and try opening it once.
  2. Dismiss the warning (click **Done** or **Cancel** — do not move the app to Trash).
  3. Open **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway** next to MyMFC.
  4. Click **Open Anyway** again and confirm with Touch ID or your macOS password.

## Build from Source

On **Windows 11 x64** (PowerShell in the repository root):

```powershell
.\scripts\setup-windows.ps1 -CheckOnly
.\scripts\setup-windows.ps1
npm run tauri dev
npm run tauri build
```

The setup script checks MSVC, Windows 11 SDK, WebView2, Git, Node LTS, and stable Rust MSVC ([Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)). See also the [Ubuntu build instructions](docs/LINUX.md#build-and-check) and [macOS Apple Silicon build instructions](docs/MACOS.md#build-on-an-apple-silicon-mac).

## Documentation

| Topic | Document |
| --- | --- |
| User & Feature Guide | [docs/GUIDE.md](docs/GUIDE.md) — Wallet workflow, schedules, Smart Mining, updates, and Windows setup details |
| Platform Guides | [docs/LINUX.md](docs/LINUX.md) · [docs/MACOS.md](docs/MACOS.md) — Installation, mining components, and platform builds |
| Security & Audit | [docs/SECURITY.md](docs/SECURITY.md) · [docs/WALLET-AUDIT.md](docs/WALLET-AUDIT.md) — Process boundary, update signing, and audit notes |
| Architecture | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) · [docs/CONCURRENCY.md](docs/CONCURRENCY.md) — System design and CPU/GPU concurrency |
| Release verification | [Rebuild packages and verify SHA256SUMS](docs/REPRODUCIBLE_BUILDS.md) |
| Testing & Parity | [docs/TESTING.md](docs/TESTING.md) · [docs/FUNCTIONAL_PARITY.md](docs/FUNCTIONAL_PARITY.md) — Verification checks and Windows parity audit |
| Planning | [docs/ROADMAP.md](docs/ROADMAP.md) · [docs/RESEARCH.md](docs/RESEARCH.md) — Roadmap toward 1.0 and verified integration notes |
| Third-Party Notices | [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — Upstream mining helpers and dependency licenses |

## License

MyMFC is licensed under the [MIT License](LICENSE).

Copyright (c) 2026 Roman Filipenko, operating under the Fraille brand.

Third-party components retain their respective licenses. See [Third-party notices](THIRD_PARTY_NOTICES.md).
