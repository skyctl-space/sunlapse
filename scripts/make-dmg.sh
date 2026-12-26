#!/bin/bash
# Puts the finished app on a disk image with our window (crates/app/dmg): make-dmg.sh BUNDLE_FOLDER. Tauri can make one too, but it asks Finder
# to arrange the window, which it leaves out where nobody is logged in, as on GitHub's Macs.
set -euo pipefail
here="$(cd "$(dirname "$0")/../crates/app/dmg" && pwd)"
app="$1/macos/SunLapse.app"
to="$1/dmg"
[ -d "$app" ] || { echo "$app is not there" >&2; exit 1; }
tools="$(mktemp -d)"
trap 'rm -rf "${tools:?}"' EXIT
python3 -m venv "$tools"
"$tools/bin/pip" install --quiet --disable-pip-version-check --only-binary :all: --require-hashes -r "$here/requirements.txt"
mkdir -p "$to"
rm -f "$to/SunLapse.dmg"
"$tools/bin/dmgbuild" -s "$here/settings.py" -D app="$app" -D here="$here" SunLapse "$to/SunLapse.dmg"
