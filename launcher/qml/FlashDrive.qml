// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// The way from a downloaded file to the installer, until it can start straight from here
Group {
    // windows, vacant, entire, or empty when only downloading
    property string choice
    // The flash drive is made, only starting from it is left
    property bool written: false
    first: true
    Explanation { visible: !written; headline: qsTr("You will need a flash drive for the installation"); text: qsTr("Starting it straight from %1 isn't ready yet. First we want to be sure that %1 always starts again afterwards.").arg(Installer.system) }
    CardRow { visible: !written; character: "disk"; label: qsTr("Get a flash drive for at least 8 GB"); description: qsTr("Everything on it will be erased.") }
    CardRow { visible: !written; character: "downloads"; label: qsTr("Write the downloaded file to it"); description: qsTr("Copying isn't enough, use a program for disk images, such as Fedora Media Writer or balenaEtcher. The file is %1 in the Downloads folder.").arg(Installer.file) }
    CardRow { character: "again"; label: qsTr("Restart with the flash drive plugged in"); description: qsTr("If %1 starts instead, restart and press the key for choosing where to start from. It is usually F12, F11, F8 or Esc.").arg(Installer.system) }
    CardRow {
        visible: choice !== ""
        character: "checkmark"
        label: choice === "windows" ? qsTr("Choose Install and then Next to Windows") : choice === "vacant" ? qsTr("Choose Install and then Into the free space") : qsTr("Choose Install and then Erase the disk and use all of it")
        description: qsTr("Until you confirm it there, nothing on the disk changes.")
    }
}
