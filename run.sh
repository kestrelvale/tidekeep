#!/usr/bin/env bash
# 本机 Homebrew 的 rustc 是 x86_64 构建，而 CommandLineTools 只有 arm64 slice，
# 链接必失败（unable to load libxcrun ... need 'x86_64'）。所以工具链装在仓库内，
# 第一次跑这个脚本会自动装，不碰系统 /usr/local 和 ~/.cargo。
#
#   ./run.sh run --bin studio -- probe https://live.bilibili.com/6
#   ./run.sh test
set -euo pipefail
cd "$(dirname "$0")"

export RUSTUP_HOME="$PWD/.rustup"
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"
export PATH="$CARGO_HOME/bin:$PATH"

if ! command -v cargo >/dev/null 2>&1; then
  echo "仓库内没有工具链，开始安装（只装仓库内，约 1 分钟）…"
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --no-modify-path --default-toolchain stable --profile minimal
fi

for bin in ffmpeg ffprobe; do
  command -v "$bin" >/dev/null 2>&1 || { echo "缺 $bin：brew install ffmpeg" >&2; exit 1; }
done

exec cargo "$@"
