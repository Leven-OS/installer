// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

Item {
    id: progress
    property bool besideWindows
    signal again()
    readonly property string status: Installer.status
    function reason(ch) {
        switch (ch) {
        case "disk-differs-linux": return qsTr("There is another Linux on the disk already and it would stop starting. Nothing was changed.")
        case "disk-low-spots-start": return qsTr("There is no room on the partition Windows starts from. Nothing was changed.")
        case "disk-changed-se": return qsTr("The disks have changed since you chose. Nothing was changed, choose again.")
        case "already-running": return qsTr("The installation is already running in another window.")
        case "disk-vanished": return qsTr("The disk disappeared. Check that it is connected.")
        case "disk-inUse-se": return qsTr("Something from the disk is open right now. Close it and try again.")
        }
        return besideWindows ? qsTr("Windows and your files are untouched. You can try again.") : qsTr("The system on the flash drive works as before. You can try again.")
    }
    Column {
        anchors.centerIn: parent
        width: Math.min(420, parent.width - 2 * Tokens.space5); spacing: Tokens.space4
        Character { anchors.horizontalCenter: parent.horizontalCenter; visible: progress.status !== "is_running"; name: progress.status === "done" ? "checkmark" : "warnings"; extent: 40; tint: progress.status === "done" ? Tokens.accent : Tokens.error }
        TextLabel {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; styleName: "big"
            text: progress.status === "done" ? qsTr("Installed") : progress.status === "error" ? qsTr("The installation didn't work") : qsTr("Installing")
        }
        TextLabel {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: Tokens.text2
            text: progress.status === "error" ? progress.reason(Installer.error)
                : progress.status === "done" ? (progress.besideWindows ? qsTr("After the restart unplug the flash drive. When the computer starts, you choose between the system and Windows.") : qsTr("After the restart unplug the flash drive."))
                : Installer.step === "duplicate" ? qsTr("Copying the system. Don't turn the computer off.")
                : Installer.step === "app" ? qsTr("Copying the apps. Don't turn the computer off.")
                : qsTr("Getting things ready. Don't turn the computer off.")
        }
        Indicator { visible: progress.status === "is_running"; ratio: Installer.ratio }
        TextButton { visible: progress.status !== "is_running"; anchors.horizontalCenter: parent.horizontalCenter; main: true; least: 160; text: progress.status === "done" ? qsTr("Restart") : qsTr("Try again"); onTapped: progress.status === "done" ? Installer.reboot() : progress.again() }
    }
}
