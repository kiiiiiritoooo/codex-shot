#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# A local macOS build. A fixture build is never installed or bundled.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cache="${CODEX_SHOT_CACHE:-$HOME/.cache/codex-shot}"
source_root="$cache/src"
preset=snow-shot-macos-arm64-fast
build="$source_root/build/$preset"
fixture=OFF
case "${1:-}" in
    --capture-test) fixture=ON ;;
    "") ;;
    *) echo "Usage: $0 [--capture-test]" >&2; exit 2 ;;
esac
[[ "$(uname -ms)" == "Darwin arm64" ]] || { echo 'Requires Apple Silicon.' >&2; exit 1; }
[[ "$cache" = /* && "$cache" != / && "$cache" != *' '* && "$cache" != *'>'* ]] ||
    { echo 'Use an absolute build cache path without spaces or shell operators.' >&2; exit 1; }
export PATH="$cache/bin:$cache/venv/bin:/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
export CC=/usr/bin/clang CXX=/usr/bin/clang++ CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER=/usr/bin/clang
export MACOSX_DEPLOYMENT_TARGET=15.0 VCPKG_DISABLE_METRICS=1
export SNOW_QT_STATIC_DIR="${SNOW_QT_STATIC_DIR:-$cache/qt-static/lib/cmake/Qt6}"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.97.1}"
export LIBCLANG_PATH="${LIBCLANG_PATH:-$(xcode-select -p)/usr/lib}"
export CARGO_NET_GIT_FETCH_WITH_CLI=true
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-7}" VCPKG_MAX_CONCURRENCY="${VCPKG_MAX_CONCURRENCY:-9}"
python="${Python3_EXECUTABLE:-$(command -v python3.12)}"
# Do not sign a test harness with the real app's identity. Production builds
# always use the same signer at configure, deployment and final bundle sealing.
identity=-
if [[ "$fixture" == OFF ]]; then
    identity="$("$python" -B "$root/scripts/codex_shot_signing.py" identity)"
    [[ "$identity" =~ ^[0-9A-F]{40}$ ]] ||
        { echo 'Missing fixed Codex Shot signing identity.' >&2; exit 2; }
fi
ocr="${CODEX_SHOT_OCR_BINARY:-}"
if [[ -z "$ocr" && -f "$cache/ocr-1.9.3/snow-ocr-process" ]]; then
    ocr="$cache/ocr-1.9.3/snow-ocr-process"
fi
if [[ -n "$ocr" ]]; then
    /usr/bin/codesign --verify --strict "$ocr"
fi
mkdir -p "$source_root"
cd "$root"
if [[ "$source_root" != "$root" ]]; then
    # Keep the working tree and the toolchain cache independent. Some upstream
    # dependencies do not escape spaces or > in generated build commands.
    rsync -a --exclude='.tools/' --exclude='.git' --exclude='/build/' \
        --exclude='target/' --exclude='.DS_Store' ./ "$source_root/"
fi
export SHOT_RENDER_DIR="$root/build/codex-shot-views"
export SHOT_TEST_QM="$build/snow_shot/snow_shot_zh_CN.qm"
mkdir -p "$SHOT_RENDER_DIR"
cd "$source_root"
if [[ ! -x .tools/vcpkg/vcpkg || ! -f "$SNOW_QT_STATIC_DIR/Qt6Config.cmake" ]]; then
    bash scripts/bootstrap-macos.sh "$preset" --skip-qt-validation
fi
if [[ ! -f "$SNOW_QT_STATIC_DIR/Qt6Config.cmake" ]]; then
    [[ "$SNOW_QT_STATIC_DIR" == "$cache/qt-static/lib/cmake/Qt6" ]] ||
        { echo "Invalid SNOW_QT_STATIC_DIR" >&2; exit 1; }
    bash scripts/build-static-qt.sh --install-prefix "$cache/qt-static" --arch arm64 \
        --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-9}"
fi
# CMake's intermediate bundle has the installed app's identifier, too. Only
# restore it while building so macOS doesn't offer it in the privacy settings.
raw="$build/snow_shot/snow_shot.app"
stage=""
save_build_bundles() {
    local bundle
    local bundles=("$raw")
    if [[ -n "$stage" ]]; then
        bundles+=("$stage/snow_shot.app" "$stage/Codex Shot.app")
    fi
    for bundle in "${bundles[@]}"; do
        if [[ -d "$bundle" && ! -L "$bundle" && ! -e "$bundle.saved" && ! -L "$bundle.saved" ]]; then
            mv "$bundle" "$bundle.saved"
        fi
    done
}
trap save_build_bundles EXIT
if [[ ! -e "$raw" && ! -L "$raw" && -d "$raw.saved" && ! -L "$raw.saved" ]]; then
    mv "$raw.saved" "$raw"
fi
bash scripts/build.sh "$preset" --skip-bootstrap --target snow_shot \
    --target snow-shot-codex-tests --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-9}" -- \
    -DSNOW_APPS_BUILD_SNOW_SHOT_MINI=OFF -DSNOW_APPS_PACKAGE_SNOW_SHOT=OFF \
    -DSNOW_MACOS_CODESIGN_IDENTITY="$identity" -DCODEX_SHOT_BUILD_TESTS=ON \
    -DCODEX_SHOT_CAPTURE_FIXTURE="$fixture" -DPython3_EXECUTABLE="$python" \
    -DCODEX_SHOT_OCR_BINARY="$ocr"
if [[ "$fixture" == ON ]]; then
    ctest --test-dir "$build" -R '^snow-shot-codex-capture$' --output-on-failure --no-tests=error
    exit 0
fi
grep -qx 'CODEX_SHOT_CAPTURE_FIXTURE:BOOL=OFF' "$build/CMakeCache.txt"
cmake --build "$build" --target snow-shot-single-instance-coordinator-tests \
    snow-shot-pdf-export-tests snow-shot-screenshot-image-file-service-tests \
    snow-shot-app-permissions-tests snow-shot-global-shortcut-manager-tests \
    snow-shot-memory-optimization-controller-tests snow-shot-configuration-schema-tests \
    --parallel "${CMAKE_BUILD_PARALLEL_LEVEL:-9}"
ctest --test-dir "$build" -R '^snow-shot-(codex|single-instance-coordinator|pdf-export|screenshot-image-file-service|app-permissions|global-shortcut-manager|memory-optimization-controller|configuration-schema)-tests$' \
    --output-on-failure --no-tests=error
stage="$(mktemp -d "$cache/package.XXXXXXXX")"
cmake --install "$build" --prefix "$stage" --component SnowShot
app="$stage/Codex Shot.app"
mv "$stage/snow_shot.app" "$app"
bin="$app/Contents/MacOS"
plist="$app/Contents/Info.plist"
mv "$bin/snow_shot" "$bin/codex_shot"
mv "$bin/snow-shot-mcp" "$bin/codex-shot-mcp"
/usr/bin/plutil -replace CFBundleExecutable -string codex_shot "$plist"
[[ "$(/usr/bin/plutil -extract CFBundleIdentifier raw "$plist")" == local.codexshot.app ]]
[[ ! -e "$app/Contents/Frameworks/Sparkle.framework" ]]
/usr/bin/codesign --force --sign "$identity" "$app"
"$python" -B scripts/codex_shot_signing.py verify "$app"
"$python" scripts/snow-shot-macos-ocr.py verify --arch arm64 \
    --manifest snow_shot/packaging/snow-shot-ocr-asset-manifest.json \
    --runtime-dir "$bin" --app "$app" --report "$stage/ocr-verification.json"
/usr/bin/ditto -c -k --keepParent "$app" "$stage/Codex Shot.zip"
# Keep the normal .app name inside the zip, but avoid leaving another launchable
# copy in every build directory. Run the offscreen probe only on the saved copy.
save_build_bundles
trap - EXIT
"$app.saved/Contents/MacOS/codex_shot" --startup-probe
(cd "$stage" && /usr/bin/shasum -a 256 'Codex Shot.zip' > SHA256SUMS)
printf 'Verified build in %s\n' "$stage"
