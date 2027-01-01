#!/bin/bash
# Build locally without opening the upstream app or running mining helpers.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -sm) == "Darwin arm64" && $EUID != 0 ]] || exit 1
work=$(mktemp -d)
mounted=false
cleanup() {
  if $mounted; then hdiutil detach "$work/mount" || return; fi
  rm -rf -- "$work"
}
trap cleanup EXIT
if [[ $# == 1 ]]; then
  cp "$1" "$work/source.dmg"
else
  curl --proto '=https' --proto-redir '=https' -fsSL \
    https://github.com/TheHmmka/MFCMiner/releases/download/v1.9.4/MFC-Miner-1.9.4-macOS-arm64.dmg -o "$work/source.dmg"
fi
(cd "$work"; echo '73234379dc3441b1e29c74ce2cb84ecd68e47603c9c5ac48853a62e8d0457aea  source.dmg' | shasum -a 256 -c -)
mkdir "$work/mount"
hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$work/mount" "$work/source.dmg" >/dev/null
mounted=true
src="$work/mount/MFC Miner.app/Contents"
stage="$work/components"
mkdir "$stage"
install -m755 "$src/Helpers/"{mfc-node,MFCMetalMiner} "$stage/"
install -m644 "$src/Resources/"{chain-spec.raw.json,LICENSE.txt,MFCoin-node-LICENSE.txt,THIRD-PARTY.txt} "$stage/"
hdiutil detach "$work/mount"
mounted=false
verify() (
  cd "$1"
  shasum -a 256 -c - <<'PINS'
6f6d918315f375f899b45a2cdb24dd5c48f11a4e4b243dc8f14ecdb71fd3552a  MFCMetalMiner
474700441ebae09d3cf3c87c85c7a030c94f685ea36a218aa4f89d90ed71d958  mfc-node
2c74a788aabd72f069a0fa6157a0b9ff0154c48cd2e132972d827106ca706dda  chain-spec.raw.json
dbd9bc9bac4a96355aa00505a6cccc5517373552a0c18342f1a92cfd2d48f427  LICENSE.txt
88d9b4eb60579c191ec391ca04c16130572d7eedc4a86daa58bf28c6e14c9bcd  MFCoin-node-LICENSE.txt
PINS
  for helper in mfc-node MFCMetalMiner; do
    [[ $(lipo -archs "$helper") == arm64 && -x "$helper" ]]
    codesign --verify --strict "$helper"
  done
)
verify "$stage"
config=$(node -e 'console.log(JSON.stringify({bundle:{resources:{[process.argv[1]]:"mining/"}}}))' "$stage/")
npm run tauri build -- --ci --bundles app --config "$config" -- --locked
app=src-tauri/target/release/bundle/macos/MyMFC.app
verify "$app/Contents/Resources/mining"
codesign --verify --deep --strict "$app"
