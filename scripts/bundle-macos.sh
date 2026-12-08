#!/usr/bin/env bash
# 把 release 版可执行文件打成 macOS 的 .app 包（双击即可运行）。
#
#   cargo build --release
#   ./scripts/bundle-macos.sh
#
# 产物：dist/phys-lab-calc.app 和 dist/phys-lab-calc-macos.zip
set -euo pipefail

cd "$(dirname "$0")/.."

BIN="target/release/phys-lab-calc"
APP="dist/phys-lab-calc.app"
VERSION="$(grep -m1 '^version' Cargo.toml | sed 's/.*"\(.*\)".*/\1/')"

if [[ ! -f "$BIN" ]]; then
    echo "找不到 $BIN，请先运行 cargo build --release" >&2
    exit 1
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/phys-lab-calc"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>大学物理实验数据处理</string>
    <key>CFBundleDisplayName</key>
    <string>大学物理实验数据处理</string>
    <key>CFBundleIdentifier</key>
    <string>cn.physlab.calc</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleExecutable</key>
    <string>phys-lab-calc</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>LSMinimumSystemVersion</key>
    <string>10.15</string>
</dict>
</plist>
PLIST

# 本机自用的临时签名，避免 Gatekeeper 拦截；失败也不影响运行
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || \
    echo "提示：ad-hoc 签名失败，.app 仍可直接运行"

rm -f dist/phys-lab-calc-macos.zip
ditto -c -k --keepParent "$APP" dist/phys-lab-calc-macos.zip

echo "已生成："
echo "  $APP"
echo "  dist/phys-lab-calc-macos.zip"
