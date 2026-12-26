#!/usr/bin/env bash
# Downloads the ffmpeg that goes into the installers, for one Rust target, and checks it (ADR 0012).
# Usage: scripts/fetch-ffmpeg.sh aarch64-apple-darwin
# The builds are those of the Python package imageio-ffmpeg 0.8.2; PyPI never changes a file once it is published.
set -euo pipefail

target="${1:?which target? (aarch64-apple-darwin, x86_64-pc-windows-msvc or x86_64-unknown-linux-gnu)}"
base="https://files.pythonhosted.org/packages"
exe=""
case "$target" in
  aarch64-apple-darwin)
    url="$base/dc/4d/6dd3d55215c69761ffcdd5042ac761cc8b70f2777f363e0e7850336523d0/imageio_ffmpeg-0.8.2-py3-none-macosx_12_0_arm64.whl"
    sum="113f7c0b6ea4bbc67005ddb0d8b63ed27a35b01c13c79ea9c459442f627aa4f3" ;;
  x86_64-pc-windows-msvc)
    url="$base/d9/07/73b19acba7237928a8199c5526d9370b842bf51db457c4cbe835d7d2b9cd/imageio_ffmpeg-0.8.2-py3-none-win_amd64.whl"
    sum="c5d528e1daa9c17c71d7a600c31e1a0983ca739a20dd014159b2b7431b0b1ea7"
    exe=".exe" ;;
  x86_64-unknown-linux-gnu)
    url="$base/5d/14/3b70aad546d18016d41ab45f41046ea0ab857a9b353fdf12f3f07a7a6f15/imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_x86_64.whl"
    sum="4749aa8d7c46c0c194373e97d0dba0b8cee66cd1c4fcea84a91ac37d46f79dc1" ;;
  # no release has this one; it is for those who build it themselves
  aarch64-unknown-linux-gnu)
    url="$base/1f/bb/215ed2738b3bc7ecfd2021d6017fcecfdd596615ff2ee4316e04ddd34868/imageio_ffmpeg-0.8.2-py3-none-manylinux_2_28_aarch64.whl"
    sum="adc2265a001ea60b92b11898c01e47a4d1f3ff8443d7d5992c8e907dbfe8da92" ;;
  *) echo "there is no ffmpeg for $target" >&2; exit 1 ;;
esac

out="$(cd "$(dirname "$0")/.." && pwd)/crates/app/bin"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl --fail --silent --show-error --location --retry 3 --output "$work/ffmpeg.zip" "$url"
if command -v sha256sum > /dev/null; then got="$(sha256sum "$work/ffmpeg.zip")"; else got="$(shasum -a 256 "$work/ffmpeg.zip")"; fi
if [ "${got%% *}" != "$sum" ]; then
  echo "the download is not the expected file: ${got%% *}" >&2
  exit 1
fi
# macOS and Windows both have a tar that opens zip files; in Git's shell for Windows another tar comes first, and that of Linux cannot do it
tar=tar
if [ -n "$exe" ] && [ -n "${SYSTEMROOT:-}" ]; then tar="$(cygpath "$SYSTEMROOT")/System32/tar.exe"; fi
case "$target" in
  *-linux-*) python3 -I -m zipfile -e "$work/ffmpeg.zip" "$work" ;;
  *) (cd "$work" && "$tar" -xf ffmpeg.zip) ;;
esac
mkdir -p "$out"
# the name that Tauri's externalBin expects; on Linux it goes to the app's own folder instead (tauri.release.linux.conf.json)
to="$out/ffmpeg-$target$exe"
case "$target" in *-linux-*) to="$out/ffmpeg" ;; esac
mv "$work"/imageio_ffmpeg/binaries/ffmpeg* "$to"
chmod +x "$to"
ls -l "$to"
