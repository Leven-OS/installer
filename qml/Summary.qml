// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// What is erased, what stays, who signs in; irreversible needs extra confirmation
Column {
    id: summary
    property var disk
    property string method
    property string name
    readonly property bool erases: method === "entire" && !!disk && !disk.blank
    readonly property bool key: method === "vacant" && !!disk && !!disk.bitlocker
    readonly property string kde: disk ? (disk.label || qsTr("Disk")) + ", " + Installer.extent(disk.extent) : ""
    readonly property bool confirmed: (!erases || backup.is_on) && (!key || keyCheck.is_on) && (!Installer.batteryPowered || willLast.is_on)
    onDiskChanged: cancel()
    onMethodChanged: cancel()
    function cancel() { backup.is_on = false; keyCheck.is_on = false; willLast.is_on = false }
    width: parent ? parent.width : 0
    Group {
        first: true
        CardRow { character: summary.erases ? "warnings" : "disk"; label: summary.kde; description: summary.erases ? qsTr("Everything on this disk will be erased, including documents and photos. It can't be undone.") : summary.method === "entire" ? qsTr("The disk is empty, the system will use all of it.") : qsTr("The system will use %1 of free space. What is on the disk now stays.").arg(Installer.extent(summary.disk ? summary.disk.is_vacant : 0)) }
        CardRow { visible: summary.name !== ""; character: "person"; label: summary.name; description: qsTr("Will sign in with the password you chose.") }
        CardRow { visible: Installer.fromFlashDrive; character: "clock"; label: qsTr("It takes about 5 to 15 minutes"); description: qsTr("Plug a laptop into power.") }
    }
    Group {
        visible: summary.erases || summary.key || Installer.batteryPowered
        SwitcherRow { id: backup; visible: summary.erases; label: qsTr("I have what I need saved elsewhere"); description: qsTr("On another disk, a flash drive or on the internet."); onChange: yes => is_on = yes }
        SwitcherRow { id: keyCheck; visible: summary.key; label: qsTr("I have the BitLocker key"); description: qsTr("Windows has a locked disk and may ask for the key. You will find it at account.microsoft.com/devices/recoverykey."); onChange: yes => is_on = yes }
        SwitcherRow { id: willLast; visible: Installer.batteryPowered; label: qsTr("The battery will last"); description: qsTr("The computer isn't plugged in. If it switched off, you would have to install again."); onChange: yes => is_on = yes }
    }
}
