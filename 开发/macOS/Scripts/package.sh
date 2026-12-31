#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(awk -F'"' '/^version =/ { print $2; exit }' ../Cargo.toml)
swift test -c release
swift build -c release --product Slip
bin=$(swift build -c release --show-bin-path)
out="$PWD/dist"
app="$out/轻笺.app"
mkdir -p "$app/Contents/"{MacOS,Resources}
cp "$bin/Slip" "$app/Contents/MacOS/Slip"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
<key>CFBundleExecutable</key><string>Slip</string>
<key>CFBundleName</key><string>轻笺</string>
<key>CFBundleDisplayName</key><string>轻笺 · Slip</string>
<key>CFBundleIdentifier</key><string>com.layoomiety-why.slip</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleIconFile</key><string>Slip.icns</string>
<key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
# The existing Windows ICO contains PNG entries, including the 256px master.
python3 - <<'PY'
from pathlib import Path
import struct
data = Path('../assets/slip.ico').read_bytes()
for index in range(struct.unpack_from('<H',data,4)[0]):
    w,h,_,_,_,_,size,start=struct.unpack_from('<BBBBHHII',data,6+16*index)
    if w==0 and h==0:
        Path('.build/icon.png').write_bytes(data[start:start+size])
        break
else:
    raise ValueError('missing 256px icon')
PY
icons=.build/Slip.iconset
mkdir -p "$icons"
for width in 16 32 128 256 512; do
  sips -z "$width" "$width" .build/icon.png --out "$icons/icon_${width}x${width}.png" >/dev/null
  sips -z "$((width*2))" "$((width*2))" .build/icon.png --out "$icons/icon_${width}x${width}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/Slip.icns"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"
ditto -c -k --keepParent "$app" "$out/Slip-macOS-$(uname -m).zip"
shasum -a 256 "$out/Slip-macOS-$(uname -m).zip"
