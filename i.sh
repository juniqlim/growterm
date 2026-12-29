#!/bin/bash
set -e

cargo build --release -p growterm-app

APP="/Applications/growTerm.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/growterm "$APP/Contents/MacOS/growterm"
cp assets/icon.icns "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleExecutable</key>
	<string>growterm</string>
	<key>CFBundleIdentifier</key>
	<string>com.juniqlim.growterm</string>
	<key>CFBundleName</key>
	<string>growTerm</string>
	<key>CFBundleVersion</key>
	<string>0.1.0</string>
	<key>CFBundleShortVersionString</key>
	<string>0.1.0</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>NSHighResolutionCapable</key>
	<true/>
</dict>
</plist>
EOF

# 고정된 자체 서명 인증서로 서명한다.
# adhoc(-) 서명은 재빌드마다 해시가 바뀌어 macOS 권한(TCC) 허용이 매번 초기화된다.
SIGN_ID="${GROWTERM_SIGN_ID:-MultiSoundChanger Dev}"
if security find-identity -v -p codesigning | grep -qF "$SIGN_ID"; then
	codesign --force --sign "$SIGN_ID" "$APP"
else
	echo "경고: 서명 인증서 '$SIGN_ID' 없음. adhoc 서명으로 대체 (권한이 매번 초기화됨)" >&2
	codesign --force --sign - "$APP"
fi

echo "Installed to $APP"
