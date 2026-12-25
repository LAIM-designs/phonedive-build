#!/bin/bash
# Builds loopback/ as an iOS framework. A dynamic one keeps its Rust runtime apart from DeviceHub's.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$1"; work="$(mktemp -d)"
export IPHONEOS_DEPLOYMENT_TARGET=27.0
export RUSTFLAGS="-C link-arg=-Wl,-install_name,@rpath/Loopback.framework/Loopback"
args=()
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
  sdk=iphoneos; platform=iPhoneOS
  [[ $target == *sim ]] && { sdk=iphonesimulator; platform=iPhoneSimulator; }
  SDKROOT="$(xcrun --sdk $sdk --show-sdk-path)" cargo build --release --locked --lib \
    --manifest-path "$here/loopback/Cargo.toml" --target $target --target-dir "$work/target"
  fw="$work/$target/Loopback.framework"; mkdir -p "$fw"
  cp "$work/target/$target/release/libloopback.dylib" "$fw/Loopback"
  cat > "$fw/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>Loopback</string>
<key>CFBundleIdentifier</key><string>com.laimdesigns.phonedive.Loopback</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleName</key><string>Loopback</string>
<key>CFBundlePackageType</key><string>FMWK</string>
<key>CFBundleShortVersionString</key><string>1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
<key>MinimumOSVersion</key><string>27.0</string>
</dict></plist>
P
  xcrun dyld_info -validate_only "$fw/Loopback" || true; otool -D "$fw/Loopback" | tail -1; nm -gU "$fw/Loopback" | grep -c pd_loopback_
  args+=(-framework "$fw")
done
rm -rf "$out"; mkdir -p "$(dirname "$out")"
xcodebuild -create-xcframework "${args[@]}" -output "$out"
