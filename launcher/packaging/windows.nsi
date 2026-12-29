; SPDX-FileCopyrightText: 2026 Leven OS contributors
; SPDX-License-Identifier: GPL-3.0-or-later
; One file for Windows: unpacks to a temporary folder, runs, deletes the folder. Installs nothing, asks for no administrator
Unicode true
; Faster to unpack than LZMA, a few megabytes larger
SetCompressor /SOLID zlib
RequestExecutionLevel user
SilentInstall silent
ManifestDPIAware true
Name "Leven OS"
OutFile "${OUT}"
Icon "${ICON}"
VIProductVersion "0.1.0.0"
VIAddVersionKey "ProductName" "Leven OS"
VIAddVersionKey "FileDescription" "Leven OS"
VIAddVersionKey "FileVersion" "0.1.0"
VIAddVersionKey "LegalCopyright" "Leven OS contributors, GPL-3.0-or-later"
Section
    InitPluginsDir
    ; Unpacking takes a few seconds, more when the antivirus looks at it
    Banner::show "Leven OS…"
    SetOutPath "$PLUGINSDIR\leven"
    File /r "${PROGRAM}\*"
    Banner::destroy
    ExecWait '"$PLUGINSDIR\leven\leven-launcher.exe"' $0
    ; Caches and the choice of contrast
    RMDir /r "$LOCALAPPDATA\org.levenos.launcher"
    RMDir /r "$LOCALAPPDATA\org.levenos"
    ; Out of the folder, otherwise Windows would not delete it
    SetOutPath "$TEMP"
    SetErrorLevel $0
SectionEnd
