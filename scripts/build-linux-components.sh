#!/usr/bin/env bash
# Build the optional package without installing or executing any helper.
set -euo pipefail
[[ $EUID != 0 && $(dpkg --print-architecture) == amd64 ]] || { echo "Run as an ordinary amd64 user." >&2; exit 1; }
umask 022
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
url=https://github.com/TheHmmka/MFCMiner/releases/download/v1.10.2-linux-preview/MFC-Miner-1.10.2-linux-amd64.deb
if [[ $# == 1 ]]; then
  cp -- "$1" "$work/source.deb"
else
  curl --proto '=https' --proto-redir '=https' --fail --location "$url" -o "$work/source.deb"
fi
(
  cd "$work"
  echo 'd40b1de71305a83b60cbc4ceee95260166a2e0cf4946bef97b7748d1786fba7e  source.deb' | sha256sum -c -
  dpkg-deb -x source.deb upstream
  src=upstream/usr/lib/mfc-miner
  dest=pkg/usr/lib/mymfc/mining/1.10.2
  mkdir -p "$dest" pkg/DEBIAN pkg/usr/share/doc/mymfc-mining
  install -m755 "$src"/Helpers/{mfc-node,MFCCudaMiner} "$dest/"
  install -m644 "$src/Resources/chain-spec.raw.json" "$dest/"
  install -m644 "$src"/Resources/{*LICENSE.txt,THIRD-PARTY.txt,build.txt} pkg/usr/share/doc/mymfc-mining/
  cat > pkg/DEBIAN/control <<'EOF'
Package: mymfc-mining
Version: 1.10.2-1
Architecture: amd64
Maintainer: Fraille
Depends: libc6, libgcc-s1, libstdc++6, libssl3t64
Description: Optional MyMFC Mainnet node and CPU and NVIDIA CUDA mining components
 No service is installed. Mining requires manual activation in MyMFC.
EOF
  cd "$dest"
  sha256sum -c - <<'EOF'
4881272b432799789d08ea931d8f130fcebfb114e25d627109d1d0d65d0985b8  mfc-node
5319c10cdc617c75064be8cd64e6b6100788aaab3937100af8cd432277c43225  MFCCudaMiner
2c74a788aabd72f069a0fa6157a0b9ff0154c48cd2e132972d827106ca706dda  chain-spec.raw.json
EOF
)
dpkg-deb --root-owner-group --build "$work/pkg" mymfc-mining_1.10.2-1_amd64.deb
