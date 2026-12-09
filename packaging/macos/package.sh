#!/bin/bash
set -euo pipefail

project_dir="$(cd "$(dirname "$0")/../.." && pwd)"
binary="${1:-$project_dir/target/release/primeframe}"
version=$(/usr/libexec/PlistBuddy -c 'Print:CFBundleShortVersionString' "$project_dir/packaging/macos/Info.plist")
output="$project_dir/dist/PrimeFrame-$version-macOS-arm64.pkg"
stage="$(mktemp -d "${TMPDIR:-/tmp}/primeframe-macos.XXXXXX")"
trap 'rm -rf "$stage"' EXIT

if [[ "$(lipo -archs "$binary")" != "arm64" ]]; then
    echo "This installer requires an Apple Silicon (arm64) binary." >&2
    exit 1
fi
if otool -L "$binary" | tail -n +2 | awk '{print $1}' | grep -Ev '^(/System/Library/|/usr/lib/)' ; then
    echo "The application still depends on a library outside macOS." >&2
    exit 1
fi

app="$stage/root/Applications/PrimeFrame.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources/assets/models" "$project_dir/dist"
cp "$binary" "$app/MacOS/primeframe"
cp "$project_dir/assets/models/nima_mobilenet.onnx" "$app/Resources/assets/models/"
cp "$project_dir/assets/branding/primeframe-deep.icns" "$app/Resources/"
cp "$project_dir/packaging/macos/Info.plist" "$app/"
codesign --force --sign - "$stage/root/Applications/PrimeFrame.app"
codesign --verify --deep --strict "$stage/root/Applications/PrimeFrame.app"

pkgbuild \
    --root "$stage/root" \
    --component-plist "$project_dir/packaging/macos/components.plist" \
    --install-location / \
    --identifier com.primeframe.app \
    --version "$version" \
    "$stage/PrimeFrame-component.pkg"
productbuild \
    --distribution "$project_dir/packaging/macos/Distribution.xml" \
    --resources "$project_dir/packaging/macos/resources" \
    --package-path "$stage" \
    "$stage/PrimeFrame.pkg"
mv "$stage/PrimeFrame.pkg" "$output"
