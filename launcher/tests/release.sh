#!/bin/bash
# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# A pretended release signed with a throwaway key: release.sh <folder>; prints CMake options for a build that trusts it.
# PART=<bytes> publishes the image in pieces
set -euo pipefail
D=$1; mkdir -p "$D"; K=$(mktemp -d); trap 'rm -rf "$K"' EXIT
head -c 30000000 /dev/urandom >"$D/leven-test.iso"
printf '{"product":"leven-os","version":"test","architecture":"x86_64","file":"leven-test.iso","size":%s,"sha256":"%s","part":%s,"expires":%s}\n' \
    "$(stat -c %s "$D/leven-test.iso")" "$(sha256sum "$D/leven-test.iso" | cut -d' ' -f1)" "${PART:-0}" "$(($(date +%s) + 30 * 86400))" >"$D/offer.json"
if [ -n "${PART:-}" ]; then split -b "$PART" --numeric-suffixes=1 -a 3 "$D/leven-test.iso" "$D/leven-test.iso."; rm "$D/leven-test.iso"; fi
minisign -G -W -p "$K/public" -s "$K/secret" >/dev/null; minisign -S -s "$K/secret" -m "$D/offer.json" -x "$D/offer.json.minisig" >/dev/null
echo "-DLEVEN_RELEASE_URL=http://127.0.0.1:${PORT:-8123}/offer.json -DLEVEN_RELEASE_KEY=$(tail -1 "$K/public")"
