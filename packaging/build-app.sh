#!/bin/bash
# Dựng VietReadClue.app CHƯA KÝ để thử nội bộ. Không dùng để phát hành.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
[ -n "$version" ] || { echo "không đọc được version trong Cargo.toml" >&2; exit 1; }

# Chỉ định rõ đích và thư mục build: CARGO_BUILD_TARGET, CARGO_TARGET_DIR hay cấu hình cargo đặt sẵn
# có thể đưa file vừa dựng đi nơi khác, khiến bước chép lấy nhầm file cũ.
host="$(rustc -vV | sed -n 's/^host: //p')"
[ -n "$host" ] || { echo "không đọc được đích của rustc" >&2; exit 1; }
# Giữ lại thông điệp của cargo để biết crate phông nằm ở đâu; lỗi biên dịch vẫn hiện trên stderr.
messages="$(mktemp)"
trap 'rm -f "$messages"' EXIT
cargo build --release --locked -p rc-main --target "$host" --target-dir "$root/target" \
  --message-format=json-render-diagnostics > "$messages"

out="$root/target/package"
app="$out/VietReadClue.app"
zip="VietReadClue-$version-$(uname -m)-unsigned.zip"
rm -rf "$app" "$out/$zip" "$out/$zip.sha256"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/target/$host/release/rc-main" "$app/Contents/MacOS/VietReadClue"
# Phông Be Vietnam Pro nhúng trong file chạy; giấy phép OFL phải đi cùng.
cp "$root/crates/rc-app/assets/fonts/OFL.txt" "$app/Contents/Resources/OFL-BeVietnamPro.txt"
# Phông mặc định của egui cũng nằm trong file chạy. Khi đổi phiên bản crate thì soát lại danh sách phông
# trong packaging/FONTS.txt rồi mới sửa số phiên bản ở đây.
fonts="$(grep -o '"manifest_path":"[^"]*/epaint_default_fonts-0\.38\.1/Cargo\.toml"' "$messages" | cut -d'"' -f4 | sort -u)" ||
  { echo "bản build không dùng epaint_default_fonts 0.38.1: soát lại danh sách phông" >&2; exit 1; }
fonts="${fonts%/Cargo.toml}/fonts"
cp "$fonts/Hack-Regular.txt" "$app/Contents/Resources/LICENSE-Hack.txt"
cp "$fonts/UFL.txt" "$app/Contents/Resources/LICENSE-Ubuntu-Light-UFL.txt"
cp "$fonts/emoji-icon-font-mit-license.txt" "$app/Contents/Resources/LICENSE-egui-icons-MIT.txt"
cp "$root/packaging/FONTS.txt" "$app/Contents/Resources/FONTS.txt"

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
