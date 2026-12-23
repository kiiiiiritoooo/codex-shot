#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
set -euo pipefail
source_dir="$(cd "$(dirname "$0")" && pwd)"
app="$HOME/Applications/Antigravity VPN.app"
link="$HOME/Desktop/Antigravity.app"
for dir in /Applications/Antigravity.app "$HOME/Applications/Antigravity.app"; do
    if [[ -f "$dir/Contents/Resources/icon.icns" ]] && [[ "$(plutil -extract CFBundleIdentifier raw "$dir/Contents/Info.plist")" == com.google.antigravity ]]; then
        icon="$dir/Contents/Resources/icon.icns"
        break
    fi
done
[[ -n "${icon:-}" ]] || { echo 'Install Antigravity first.' >&2; exit 1; }
[[ ! -e "$app" && ! -L "$app" ]] || { echo "Already exists: $app" >&2; exit 1; }
[[ ! -e "$link" && ! -L "$link" ]] || { echo "Already exists: $link" >&2; exit 1; }
mkdir -p "$HOME/Applications" "$HOME/Desktop"
stage="$(mktemp -d "$HOME/Applications/.antigravity.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
bundle="$stage/Antigravity VPN.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 755 "$source_dir/launcher" "$bundle/Contents/MacOS/launcher"
cp "$icon" "$bundle/Contents/Resources/icon.icns"
plist="$bundle/Contents/Info.plist"
plutil -create xml1 "$plist"
plutil -insert CFBundleName -string "Antigravity VPN" "$plist"
plutil -insert CFBundleIdentifier -string "local.sch.antigravityclash" "$plist"
plutil -insert CFBundleExecutable -string launcher "$plist"
plutil -insert CFBundleIconFile -string icon.icns "$plist"
plutil -insert LSUIElement -bool true "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert CFBundleVersion -string 1 "$plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
mv "$bundle" "$app"
ln -s "$app" "$link"
echo "$link"
