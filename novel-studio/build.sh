#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
source env.sh

platform="$(uname -s)"
suffix=""
case "$platform" in
  Darwin|Linux) ;;
  MINGW*|MSYS*|CYGWIN*)
    suffix=".exe"
    python scripts/windows_icon.py
    ;;
  *) echo "Unsupported platform: $platform" >&2; exit 1;;
esac

if [[ ! -d node_modules ]]; then
  npm ci --no-audit --no-fund
fi
npm run build
cargo build --locked --release --bins
out="${CARGO_TARGET_DIR:-target}/release"
mkdir -p bin
install_executable() {
  cp "$1" "$2.next"
  chmod +x "$2.next"
  mv -f "$2.next" "$2"
}
install_executable "$out/novel-mcp$suffix" "bin/novel-mcp$suffix"
if [[ "$platform" == Darwin ]]; then
  app="Novel Studio.app/Contents"
  mkdir -p "$app/MacOS" "$app/Resources"
  install_executable "$out/novel-studio" "$app/MacOS/novel-studio"
  cp icons/icon.icns "$app/Resources/"
  cp Info.plist "$app/"
  codesign --force --sign - "Novel Studio.app"
  codesign --verify --strict "Novel Studio.app"
else
  install_executable "$out/novel-studio$suffix" "bin/novel-studio$suffix"
fi
