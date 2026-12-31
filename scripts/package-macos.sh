#!/bin/bash
# Package an already verified Apple Silicon build without starting the app or helpers.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -sm) == "Darwin arm64" ]] || exit 1
version=$(node -p "require('./package.json').version")
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-(dev|rc)\.[0-9]+)?$ ]] || exit 1
bundle=src-tauri/target/release/bundle
app="$bundle/macos/MyMFC.app"
verify_app() {
  local path="$1"
  [[ $(plutil -extract CFBundleIdentifier raw "$path/Contents/Info.plist") == "com.fraille.mymfc" ]]
  [[ $(plutil -extract CFBundleShortVersionString raw "$path/Contents/Info.plist") == "$version" ]]
  [[ $(lipo -archs "$path/Contents/MacOS/mymfc") == arm64 ]]
  cmp src-tauri/icons/icon.icns "$path/Contents/Resources/icon.icns"
  codesign --verify --deep --strict "$path"
}
verify_app "$app"
work=$(mktemp -d)
mounted=false
cleanup() {
  if $mounted; then hdiutil detach "$work/mount" || return; fi
  rm -rf -- "$work"
}
trap cleanup EXIT
mkdir "$work/root" "$work/mount"
ditto "$app" "$work/root/MyMFC.app"
ln -s /Applications "$work/root/Applications"
hdiutil create -quiet -fs HFS+ -format UDZO -volname MyMFC -srcfolder "$work/root" "$work/package.dmg"
hdiutil verify -quiet "$work/package.dmg"
hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$work/mount" "$work/package.dmg"
mounted=true
verify_app "$work/mount/MyMFC.app"
[[ $(readlink "$work/mount/Applications") == /Applications ]]
hdiutil detach -quiet "$work/mount"
mounted=false
mkdir -p "$bundle/dmg"
mv "$work/package.dmg" "$bundle/dmg/MyMFC_${version}_aarch64.dmg"
