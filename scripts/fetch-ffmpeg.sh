#!/usr/bin/env bash
# Downloads the ffmpeg that goes into the installers, for one Rust target, and checks it (ADR 0012).
# Usage: scripts/fetch-ffmpeg.sh aarch64-apple-darwin
# The builds are those of the Python package imageio-ffmpeg 0.8.2; PyPI never changes a file once it is published.
set -euo pipefail

target="${1:?which target? (aarch64-apple-darwin, x86_64-apple-darwin or x86_64-pc-windows-msvc)}"
base="https://files.pythonhosted.org/packages"
exe=""
case "$target" in
  aarch64-apple-darwin)
    url="$base/dc/4d/6dd3d55215c69761ffcdd5042ac761cc8b70f2777f363e0e7850336523d0/imageio_ffmpeg-0.8.2-py3-none-macosx_12_0_arm64.whl"
    sum="113f7c0b6ea4bbc67005ddb0d8b63ed27a35b01c13c79ea9c459442f627aa4f3" ;;
  x86_64-apple-darwin)
    url="$base/9a/ba/3fec33193ac1ac28eb1a096d753955fa1db6cb09affc9eb935f3f6abbb2f/imageio_ffmpeg-0.8.2-py3-none-macosx_10_13_x86_64.whl"
    sum="f9cbd6416cf0238f0e94167d91b3326b22d4588eeae1fd788c2e7cac9fc0c7c5" ;;
  x86_64-pc-windows-msvc)
    url="$base/d9/07/73b19acba7237928a8199c5526d9370b842bf51db457c4cbe835d7d2b9cd/imageio_ffmpeg-0.8.2-py3-none-win_amd64.whl"
    sum="c5d528e1daa9c17c71d7a600c31e1a0983ca739a20dd014159b2b7431b0b1ea7"
    exe=".exe" ;;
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
# macOS and Windows both have a tar that opens zip files; in Git's shell for Windows another tar comes first
tar=tar
if [ -n "$exe" ] && [ -n "${SYSTEMROOT:-}" ]; then tar="$(cygpath "$SYSTEMROOT")/System32/tar.exe"; fi
(cd "$work" && "$tar" -xf ffmpeg.zip)
mkdir -p "$out"
# the name that Tauri's externalBin expects
mv "$work"/imageio_ffmpeg/binaries/ffmpeg* "$out/ffmpeg-$target$exe"
chmod +x "$out/ffmpeg-$target$exe"
ls -l "$out/ffmpeg-$target$exe"
