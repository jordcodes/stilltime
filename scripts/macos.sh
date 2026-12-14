#!/bin/bash
set -euo pipefail
arch=${1:-$(uname -m)}
case "$arch" in
  arm64) host=aarch64-apple-darwin; suffix=arm64 ;;
  x86_64) host=x86_64-apple-darwin; suffix=x64 ;;
  *) exit 2 ;;
esac
bin=target/release/stilltime
if [[ "$arch" == "$(uname -m)" ]]; then
  cargo build --release --locked
else
  cargo build --release --locked --target "$host"
  bin=target/$host/release/stilltime
fi
version=$(awk -F '"' '/^version =/{print $2;exit}' Cargo.toml)
bundle="dist/$suffix/StillTime.app"
zip="stilltime-macos-$suffix.zip"
rm -rf "dist/$suffix" "dist/$zip" "dist/$zip.sha256"
mkdir -p "$bundle/Contents/"{MacOS,Resources}
cp "$bin" "$bundle/Contents/MacOS/StillTime"
cp assets/StillTime.icns "$bundle/Contents/Resources/"
cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>StillTime</string>
<key>CFBundleDisplayName</key><string>StillTime</string>
<key>CFBundleIdentifier</key><string>org.stilltime.desktop</string>
<key>CFBundleExecutable</key><string>StillTime</string>
<key>CFBundleIconFile</key><string>StillTime.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict "$bundle"
cp LICENSE README.md CONTRIBUTING.md "dist/$suffix/"
mkdir -p "dist/$suffix/docs"
cp docs/*.md docs/example.json docs/practice.json "dist/$suffix/docs/"
mkdir -p "dist/$suffix/notices"
cp notices/*.txt "dist/$suffix/notices/"
cargo bundle-licenses --format json --output "dist/$suffix/THIRD-PARTY.json"
(cd dist && ditto -c -k --sequesterRsrc "$suffix" "$zip" && shasum -a 256 "$zip" > "$zip.sha256")
