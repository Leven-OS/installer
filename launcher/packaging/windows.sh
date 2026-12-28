#!/bin/bash
# SPDX-FileCopyrightText: 2026 Leven OS contributors
# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the launcher for Windows on Linux into one program: windows.sh <Qt for MinGW> <folder> [CMake options]
# Needs Qt of the same version for Linux, MinGW with POSIX threads, Rust with x86_64-pc-windows-gnu, NSIS, rsvg-convert, ImageMagick
set -euo pipefail
Q=$(realpath "$1") B=$(realpath -m "$2"); shift 2
here=$(cd "$(dirname "$0")" && pwd) M=x86_64-w64-mingw32; mkdir -p "$B"
host=$(qmake6 -query QT_INSTALL_LIBS)/cmake
version=$(qmake6 -query QT_VERSION); grep -q "PACKAGE_VERSION \"$version\"" "$Q"/lib/cmake/Qt6/Qt6ConfigVersion*.cmake || { echo "Qt for Windows must be $version, the same as here"; exit 1; }
for v in 16 32 48 64 256; do rsvg-convert -w $v -h $v -o "$B/icon-$v.png" "$here/icon.svg"; done
convert "$B"/icon-{16,32,48,64,256}.png "$B/launcher.ico"
cmake -G Ninja -S "$here/.." -B "$B" -DCMAKE_BUILD_TYPE=Release -DCMAKE_SYSTEM_NAME=Windows -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
    -DCMAKE_C_COMPILER=$M-gcc-posix -DCMAKE_CXX_COMPILER=$M-g++-posix -DCMAKE_RC_COMPILER=$M-windres -DCMAKE_FIND_ROOT_PATH="$Q;/usr/$M" \
    -DCMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_PACKAGE=ONLY \
    -DCMAKE_PREFIX_PATH="$Q" -DQT_HOST_PATH=/usr -DQT_HOST_PATH_CMAKE_DIR="$host" -DQt6LinguistTools_DIR="$host/Qt6LinguistTools" -DRUST_TARGET=x86_64-pc-windows-gnu -Wno-dev "$@"
cmake --build "$B"

# Only what the program uses: its libraries, the QML modules it imports and four plugins
D=$B/program; rm -rf "$D"; mkdir -p "$D"/{platforms,imageformats,tls,qml/QtQuick,qml/QtQml,data/fonts}
cp "$B"/leven-launcher.exe "$B"/leven-launcher-helper.exe "$D/"
$M-strip "$D"/*.exe
cp "$Q/plugins/platforms/qwindows.dll" "$D/platforms/"; cp "$Q/plugins/imageformats/qjpeg.dll" "$D/imageformats/"; cp "$Q/plugins/tls/qschannelbackend.dll" "$D/tls/"
cp -r "$Q"/qml/QtQml/. "$D/qml/QtQml/"; cp "$Q"/qml/QtQuick/{qmldir,*.dll,*.qmltypes} "$D/qml/QtQuick/"
for m in Effects Shapes Window; do cp -r "$Q/qml/QtQuick/$m" "$D/qml/QtQuick/"; done
cp -r "$B/share/fonts/." "$D/data/fonts/"
printf '[Paths]\nPrefix=.\nPlugins=.\nQmlImports=qml\n' >"$D/qt.conf"
find "$D" -name '*.qmltypes' -delete
libraries() { $M-objdump -p "$1" | sed -n 's/.*DLL Name: //p'; }
while :; do
    added=0
    while read -r f; do for l in $(libraries "$f"); do
        [ ! -e "$D/$l" ] || continue
        o=$(ls "$Q/bin/$l" /usr/lib/gcc/$M/*-posix/"$l" /usr/$M/lib/"$l" 2>/dev/null | head -1) || true
        # The rest comes with Windows
        [ -z "$o" ] || { cp "$o" "$D/"; added=1; }
    done; done < <(find "$D" -name '*.dll' -o -name '*.exe')
    [ $added = 1 ] || break
done
makensis -V2 -NOCD "-DPROGRAM=$D" "-DICON=$B/launcher.ico" "-DOUT=$B/leven-os.exe" "$here/windows.nsi"
ls -la "$B/leven-os.exe"; du -sh "$D"
