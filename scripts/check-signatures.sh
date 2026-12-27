#!/bin/bash
# Checks the signature of every update in a folder against the key that is in the app, as the app does before it installs one (ADR 0017):
# check-signatures.sh FOLDER. A signature is that of minisign, Ed25519 over the BLAKE2 sum of the file. It needs OpenSSL 3.
set -euo pipefail
conf="$(dirname "$0")/../crates/app/tauri.conf.json"
tmp="$(mktemp -d)"
trap 'rm -rf "${tmp:?}"' EXIT
bytes() { tail -c "+$(($1 + 1))" | head -c "$2"; } # FROM COUNT

# two letters, the number of the key, and the key
jq -r .plugins.updater.pubkey "$conf" | base64 -d | sed -n 2p | base64 -d > "$tmp/key"
{ printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; bytes 10 32 < "$tmp/key"; } > "$tmp/key.der"
signed() { # MESSAGE SIGNATURE
  openssl pkeyutl -verify -pubin -keyform DER -inkey "$tmp/key.der" -rawin -in "$1" -sigfile "$2" > /dev/null
}

checked=0
for s in "$1"/*.sig; do
  f="${s%.sig}" name="$(basename "${s%.sig}")"
  [ -f "$f" ] || { echo "$name: there is a signature, but no such file" >&2; exit 1; }
  base64 -d < "$s" > "$tmp/lines"
  sed -n 2p "$tmp/lines" | base64 -d > "$tmp/first"
  sed -n 4p "$tmp/lines" | base64 -d > "$tmp/second"
  [ "$(head -c 2 "$tmp/first")" = ED ] || { echo "$name: an unknown kind of signature" >&2; exit 1; }
  cmp -s <(bytes 2 8 < "$tmp/first") <(bytes 2 8 < "$tmp/key") || { echo "$name: signed with another key than the one in the app" >&2; exit 1; }
  bytes 10 64 < "$tmp/first" > "$tmp/signature"
  openssl dgst -blake2b512 -binary "$f" > "$tmp/sum"
  signed "$tmp/sum" "$tmp/signature" || { echo "$name: the signature does not fit the file" >&2; exit 1; }
  # the comment, with the file's name in it, is signed together with the signature
  { cat "$tmp/signature"; sed -n 3p "$tmp/lines" | sed 's/^trusted comment: //' | tr -d '\r\n'; } > "$tmp/comment"
  signed "$tmp/comment" "$tmp/second" || { echo "$name: the comment of the signature was changed" >&2; exit 1; }
  echo "$name: the signature is fine"
  checked=$((checked + 1))
done
[ $checked -gt 0 ] || { echo "no signature in $1" >&2; exit 1; }
