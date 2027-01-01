#!/usr/bin/env bash
# Build the optional package without installing or executing any helper.
set -euo pipefail
[[ $EUID != 0 && $(dpkg --print-architecture) == amd64 ]] || { echo "Run as an ordinary amd64 user." >&2; exit 1; }
umask 022
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
url=https://github.com/TheHmmka/MFCMiner/releases/download/v1.10.4-linux-preview/MFC-Miner-1.10.4-linux-amd64.deb
if [[ $# == 1 ]]; then
  cp -- "$1" "$work/source.deb"
else
  curl --proto '=https' --proto-redir '=https' --fail --location "$url" -o "$work/source.deb"
fi
(
  cd "$work"
  echo 'ec1a2375ac4691e393fe6a4ccccb33ca43921c1fd5805f947cae0c1dd2470021  source.deb' | sha256sum -c -
  dpkg-deb -x source.deb upstream
  src=upstream/usr/lib/mfc-miner
  dest=pkg/usr/lib/mymfc/mining/1.10.4
  mkdir -p "$dest" pkg/DEBIAN pkg/usr/share/doc/mymfc-mining
  install -m755 "$src"/Helpers/{mfc-node,MFCCudaMiner} "$dest/"
  install -m644 "$src/Resources/chain-spec.raw.json" "$dest/"
  install -m644 "$src"/Resources/{*LICENSE.txt,THIRD-PARTY.txt,build.txt} pkg/usr/share/doc/mymfc-mining/
  cat > pkg/DEBIAN/control <<'EOF'
Package: mymfc-mining
Version: 1.10.4-1
Architecture: amd64
Maintainer: Fraille
Depends: libc6, libgcc-s1, libstdc++6, libssl3t64
Description: Optional MyMFC Mainnet node and CPU and NVIDIA CUDA mining components
 No service is installed. Mining requires manual activation in MyMFC.
EOF
  cd "$dest"
  sha256sum -c - <<'EOF'
64625be4e1d17f9449889ba06a2e443cc8f3411d4e0b0222f933c0f380ee1efe  mfc-node
1c23300d926bc680df2c8d25d74e441958e97a4d35d3d29b7bf2a9620bd73fbc  MFCCudaMiner
2c74a788aabd72f069a0fa6157a0b9ff0154c48cd2e132972d827106ca706dda  chain-spec.raw.json
EOF
)
dpkg-deb --root-owner-group --build "$work/pkg" mymfc-mining_1.10.4-1_amd64.deb
