#!/bin/bash
# Installs what building the window needs on Ubuntu and Debian: WebKitGTK and the libraries around it. The last two are for the AppImage.
set -euo pipefail
sudo apt-get update --quiet
sudo apt-get install --yes --quiet --no-install-recommends \
  build-essential curl file libssl-dev libwebkit2gtk-4.1-dev librsvg2-dev libxdo-dev \
  dpkg-dev xdg-utils
