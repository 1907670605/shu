#!/usr/bin/env bash
# Build from a fresh checkout and connect only this workspace to Codex.
set -euo pipefail
cd "$(dirname "$0")/novel-studio"
source env.sh

case "${1:---read-only}" in
  --read-only) mode=read-only ;;
  --read-write) mode=read-write ;;
  *) echo "用法  bash setup.sh [--read-only|--read-write]" >&2; exit 2 ;;
esac
if (( $# > 1 )); then echo "只接受一个权限参数。" >&2; exit 2; fi

case "$(uname -s)" in
  Darwin) app="Novel Studio.app"; python=python3; suffix="" ;;
  Linux) app="bin/novel-studio"; python=python3; suffix="" ;;
  MINGW*|MSYS*|CYGWIN*) app="bin/novel-studio.exe"; python=python; suffix=".exe" ;;
  *) echo "请查看 novel-studio/docs/部署.md 中的系统要求。" >&2; exit 1 ;;
esac

for tool in node npm cargo rustc "$python"; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "缺少 $tool。请按 novel-studio/docs/部署.md 安装构建依赖，或使用 GitHub Actions 的成品包。" >&2
    exit 1
  fi
done
"$python" -c 'import sys; sys.version_info >= (3,9) or sys.exit("需要 Python 3.9 或以上版本")'
npm ci --no-audit --no-fund
bash build.sh
# get_capabilities does not enumerate or open any books.
printf '{}\n' | "bin/novel-mcp$suffix" --mode "$mode" --call get_capabilities
"$python" scripts/install_codex.py --mode "$mode"
printf '桌面程序  %s/%s\n' "$PWD" "$app"
