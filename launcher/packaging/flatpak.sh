#!/bin/bash
# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the launcher as one .flatpak file: flatpak.sh <folder with platform and design> <folder> [CMake options]
# Needs flatpak-builder, cargo and, from Flathub, org.kde.Sdk//6.11 with the matching org.freedesktop.Sdk.Extension.rust-stable
set -euo pipefail
P=$(realpath "$1") B=$(realpath -m "$2"); shift 2
here=$(cd "$(dirname "$0")" && pwd); S=$B/sources
rm -rf "$S"; mkdir -p "$S/cargo"
for c in platform design; do mkdir "$S/$c"; cp -r "$P/$c/." "$S/$c/"; rm -rf "$S/$c/.git"; done
mkdir "$S/installer"; cp -r "$here"/../../{cmake,helper,launcher,qml,translations} "$S/installer/"; rm -rf "$S"/installer/helper/target "$S"/installer/launcher/helper/target
# The build itself has no network, so the Rust libraries come along
(cd "$S/installer/launcher/helper" && cargo vendor --quiet --locked "$S/cargo/vendor" >/dev/null)
printf '[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "/run/build/launcher/cargo/vendor"\n' >"$S/cargo/config.toml"
options=$(printf '"%s", ' "$@"); [ $# -gt 0 ] || options=
sed "s|, OPTIONS\]|, ${options}]|" "$here/flatpak.yml" >"$B/flatpak.yml"
cd "$B"; flatpak-builder --user --force-clean --disable-rofiles-fuse --repo=repo --state-dir=state build flatpak.yml
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo repo leven-os.flatpak org.levenos.launcher
ls -la leven-os.flatpak
