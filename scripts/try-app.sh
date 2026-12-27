#!/bin/bash
# Starts each finished app of a folder once, as somebody who downloaded it would have it, and waits until its window is there (tried.rs in
# crates/app): try-app.sh FOLDER. It installs them, so it is for GitHub's computers and not for one's own.
set -euo pipefail
out="$(cd "$1" && pwd)"
[ "${GITHUB_ACTIONS:-}" = true ] || { echo "This installs the apps. It is for the workflow Release only." >&2; exit 1; }
tmp="$(mktemp -d)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$(dirname "$0")/../Cargo.toml" | head -1)"
path() { if command -v cygpath > /dev/null; then cygpath -w "$1"; else echo "$1"; fi; }

# NAME PROGRAM...: the program ends by itself when it has written what it found
try() {
  local name=$1 file="$tmp/$1.txt" pid code=0; shift
  echo "--- $name"
  SUNLAPSE_TRY="$(path "$file")" SUNLAPSE_CONFIG="$(path "$tmp/$name.toml")" "$@" &
  pid=$!
  for _ in $(seq 120); do kill -0 $pid 2> /dev/null || break; sleep 1; done
  if kill -0 $pid 2> /dev/null; then
    echo "$name: no window after two minutes" >&2
    kill $pid || true
    return 1
  fi
  wait $pid || code=$?
  [ -f "$file" ] || { echo "$name: ended with $code, before its window was there" >&2; return 1; }
  cat "$file"
  [ $code = 0 ] && grep -qF "SunLapse $version shows its window" "$file"
}

tried=0
for f in "$out"/SunLapse-*; do
  case "$f" in
    *.dmg) # not from the disk image itself, where it only offers to copy itself
      hdiutil attach -nobrowse -readonly -mountpoint "$tmp/disk" "$f" > /dev/null
      mkdir "$tmp/from-dmg"
      ditto "$tmp/disk/SunLapse.app" "$tmp/from-dmg/SunLapse.app"
      hdiutil detach "$tmp/disk" > /dev/null
      try dmg "$tmp/from-dmg/SunLapse.app/Contents/MacOS/sunlapse-app" ;;
    *.app.tar.gz)
      mkdir "$tmp/from-update"
      tar -xzf "$f" -C "$tmp/from-update"
      try update "$tmp/from-update/SunLapse.app/Contents/MacOS/sunlapse-app" ;;
    *.exe)
      MSYS2_ARG_CONV_EXCL='*' "$f" /S
      try exe "$(cygpath "$LOCALAPPDATA")/SunLapse/sunlapse-app.exe" ;;
    *.deb)
      sudo apt-get install --yes --quiet "$f"
      try deb xvfb-run --auto-servernum sunlapse-app ;;
    *.AppImage)
      chmod +x "$f"
      # GitHub's computers lack what mounts it
      APPIMAGE_EXTRACT_AND_RUN=1 try AppImage xvfb-run --auto-servernum "$f" ;;
    *) continue ;;
  esac
  tried=$((tried + 1))
done
[ $tried -gt 0 ] || { echo "no app in $out" >&2; exit 1; }
