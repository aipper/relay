#!/usr/bin/env bash
set -euo pipefail

# Generates a VAPID private key for P4 Web Push: the raw 32-byte P-256 scalar
# encoded as unpadded base64url (43 chars), suitable for VAPID_PRIVATE_KEY.
# Store the output in docker/server.env / conf/env; never commit a real key.

if ! command -v openssl >/dev/null 2>&1; then
  echo "error: openssl is required to generate a VAPID private key" >&2
  exit 1
fi

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT

openssl ecparam -name prime256v1 -genkey -noout -out "$tmp" 2>/dev/null
openssl ec -in "$tmp" -outform DER 2>/dev/null \
  | tail -c +8 \
  | head -c 32 \
  | base64 \
  | tr '+/' '-_' \
  | tr -d '=\n'
echo
