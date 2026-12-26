#!/bin/bash
# Writes the file that the app asks for new versions (ADR 0017), from the signed files in a folder: latest-json.sh VERSION FOLDER NOTES
set -euo pipefail
version=$1 dir=$2 notes=$3
at="https://github.com/skyctl-space/sunlapse/releases/download/v$version"
part() { # the platform's name for the updater, and the file for it; without its signature this fails
  jq -n --arg k "$1" --arg f "$at/$2" --rawfile s "$dir/$2.sig" '{($k): {signature: ($s | rtrimstr("\n")), url: $f}}'
}
{
  part darwin-aarch64 "SunLapse-$version-Mac-Apple-silicon.app.tar.gz"
  part windows-x86_64 "SunLapse-$version-Windows.exe"
  # whoever installed the package gets the package again; the one without an ending is what the updater falls back to
  part linux-x86_64-deb "SunLapse-$version-Linux.deb"
  part linux-x86_64 "SunLapse-$version-Linux.AppImage"
} | jq -s --arg v "$version" --arg n "$(head -1 "$notes" | tr -d '*')" --arg d "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
  '{version: $v, notes: $n, pub_date: $d, platforms: add}' > "$dir/latest.json"
cat "$dir/latest.json"
