# Rebuilding MyMFC release packages

These steps reproduce the 1.0.2 Beta build procedure. Byte-for-byte reproducibility has not been established. Runner images, Node patch versions, SDKs, system libraries, timestamps, signatures and disk image metadata can change the output. SHA256SUMS verifies published files. It does not prove source equivalence or replace updater signatures.

## Source and environment

Use a fresh native machine or VM, Git, Node 24 with npm, rustup and a clean checkout. Use Bash (Git Bash on Windows) from the repository root after cloning. Do not use a production wallet or start mining. No signing secrets are required.

~~~bash
git clone --branch v1.0.2-dev.1 --single-branch https://github.com/Fraille/MyMFC.git
cd MyMFC
test "$(git rev-parse HEAD)" = e396b22d3591aca808296ab5b4690725c50b313f || exit 1
export RUSTUP_TOOLCHAIN=1.101.0 CARGO_BUILD_JOBS=3 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal --component clippy,rustfmt
node --version
npm --version
rustc -Vv
cargo -V
~~~

For another release, use its tag, commit, toolchain and [desktop workflow](../.github/workflows/desktop.yml) at that tag. Record the exact OS image, SDK, compiler and package versions alongside the output hashes. Compare with the [1.0.2 Beta build logs](https://github.com/Fraille/MyMFC/actions/runs/53192300296). Never regenerate lockfiles to work around an error.

### Platform prerequisites

- Windows x64 (CI windows-2025). Install Visual Studio Build Tools with Desktop development with C++, the Windows 11 SDK and WebView2. Use the x86_64-pc-windows-msvc Rust host. See [Windows setup](GUIDE.md#build-windows-from-source).
- macOS ARM64 (CI macos-15). Install Xcode and its command line tools. Use a native ARM64 shell with the aarch64-apple-darwin Rust host.
- Ubuntu 26.04 amd64. Install the following dependencies before running the shared steps.

~~~bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends build-essential pkg-config \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
  libssl-dev libdbus-1-dev libxdo-dev file patchelf curl
~~~

## Shared checks

~~~bash
set -e
npm ci
node scripts/desktop-package.mjs --check-version
if [ "$(uname)" = Darwin ]; then npm run icons -- --check; fi
npm run lint
npm test
(cd src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked)
version=$(node -p "require('./package.json').version")
bundle=src-tauri/target/release/bundle
~~~

Run only the matching section below, in the same shell. The final Node command checks the installer format and reports its SHA-256.

### Windows x64

~~~bash
npm run tauri build -- --ci --bundles nsis -- --locked
node scripts/check-wallet-worker.mjs src-tauri/target/release/mymfc.exe
node scripts/desktop-package.mjs
ls "$bundle/nsis/MyMFC_${version}_x64-setup.exe"
~~~

Check ProductVersion on both EXEs against package.json. The setup can fetch optional pinned mining components during installation. They are not required to build the installer.

### Ubuntu amd64

~~~bash
npm run tauri build -- --ci --bundles deb -- --locked
deb="./$bundle/deb/MyMFC_${version}_amd64.deb"
dpkg-deb -f "$deb" Architecture Version Depends
apt-get -s install "$deb"
root=$(mktemp -d)
dpkg-deb -x "$deb" "$root"
node scripts/check-wallet-worker.mjs "$root/usr/bin/mymfc"
node scripts/desktop-package.mjs
~~~

To rebuild the optional companion package as an ordinary user, run the following in the repository root. The script verifies a pinned upstream package and repackages its helpers without running them.

~~~bash
bash scripts/build-linux-components.sh
apt-get -s install ./mymfc-mining_1.10.4-1_amd64.deb
sha256sum mymfc-mining_1.10.4-1_amd64.deb
~~~

### macOS Apple Silicon

~~~bash
scripts/build-macos-mining.sh
scripts/package-macos.sh
node scripts/check-wallet-worker.mjs "$bundle/macos/MyMFC.app/Contents/MacOS/mymfc"
node scripts/desktop-package.mjs
ls "$bundle/dmg/MyMFC_${version}_aarch64.dmg"
~~~

The scripts verify pinned upstream binaries, app signatures and the mounted image. The upstream helpers are reused, not compiled from source. See [third-party notices](../THIRD_PARTY_NOTICES.md).

## Verify published files

Download all attached files into a separate empty directory with GitHub CLI, or use the [release page](https://github.com/Fraille/MyMFC/releases/tag/v1.0.2-dev.1). GitHub-generated source archives are excluded.

~~~bash
mkdir published
gh release download v1.0.2-dev.1 --repo Fraille/MyMFC --dir published
cd published
# Ubuntu or Git Bash
sha256sum -c SHA256SUMS
# On macOS use this instead
shasum -a 256 -c SHA256SUMS
~~~

For a single installer in PowerShell, compare the complete output with its row in SHA256SUMS.

~~~powershell
Get-FileHash .\MyMFC_1.0.2-dev.1_x64-setup.exe -Algorithm SHA256
~~~

Stop if a downloaded file fails verification. For independent builds, compare package contents and embedded versions as well as hashes. Investigate differences in binaries, dependencies and resources before attributing them to packaging.

## Publishing

Upload installers, detached signatures and update metadata to a draft before publishing. [Publish release checksums](../.github/workflows/checksums.yml) downloads every attached asset except the manifest for hashing and checks each digest against GitHub metadata. It covers published pre-releases and stable releases, excluding the rolling preview mirror. Existing manifests must match exactly. For a retry, run the workflow manually from main with the release tag. If publishing via another workflow with GITHUB_TOKEN, dispatch this workflow explicitly after publication. Review any mismatch before changing a published asset.
