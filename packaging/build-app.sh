#!/bin/bash
# Dựng VietReadClue.app CHƯA KÝ để thử nội bộ. Không dùng để phát hành.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[ -n "$version" ] || { echo "không đọc được version trong Cargo.toml" >&2; exit 1; }

cargo build --release --locked -p rc-main

out="$root/target/package"
app="$out/VietReadClue.app"
zip="VietReadClue-$version-$(uname -m)-unsigned.zip"
rm -rf "$app" "$out/$zip" "$out/$zip.sha256"
mkdir -p "$app/Contents/MacOS"
cp "${CARGO_TARGET_DIR:-$root/target}/release/rc-main" "$app/Contents/MacOS/VietReadClue"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>VietReadClue</string>
  <key>CFBundleIdentifier</key><string>io.github.zaminvo.vietreadclue</string>
  <key>CFBundleName</key><string>VietReadClue</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"

(cd "$out" && ditto -c -k --norsrc --noextattr --keepParent VietReadClue.app "$zip" && shasum -a 256 "$zip" > "$zip.sha256")
echo "Xong: $out/$zip"
