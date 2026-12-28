// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

Column {
    id: destination
    property var option
    signal chosenCount(string disk, string method)
    width: parent ? parent.width : 0
    readonly property var drives: Installer.drives
    readonly property bool unavailable: Installer.loaded && !drives.some(d => !d.entire || !d.vacant)
    function reason(d) {
        switch (d.entire) {
        case "bios": return qsTr("The computer starts in the old way (without UEFI). The system can't be installed like this. UEFI is switched on in the computer's setup.")
        case "too-small": return qsTr("The disk is too small. At least %1 is needed.").arg(Installer.extent(43e9))
        case "group": return qsTr("It works together with other disks (RAID or LVM). Erasing it could destroy data on them too.")
        case "inUse-se": return qsTr("Something from the disk is open right now. Close it and try again.")
        }
        return ""
    }
    Group {
        visible: Installer.loaded && destination.drives.length === 0; first: true
        Explanation {
            headline: qsTr("No disk found")
            text: qsTr("The computer may be hiding it behind a setting called RAID, RST or VMD. Don't switch it if you have Windows here, it might stop starting. First look up instructions for your computer.")
        }
    }
    Repeater {
        model: destination.drives.length
        Group {
            id: group
            required property int index
            readonly property var d: destination.drives[index] ?? ({})
            readonly property string contentsSummary: d.windows && d.linux ? qsTr("Windows and Linux") : d.windows ? qsTr("Windows") : d.linux ? qsTr("Linux") : d.blank ? qsTr("empty") : qsTr("files or unknown data")
            first: index === 0
            label: (d.label || qsTr("Disk")) + ", " + Installer.extent(d.extent ?? 0)
            CardRow {
                visible: group.d.vacant === ""
                character: "windows"; label: group.d.windows ? qsTr("Next to Windows") : qsTr("Into the free space")
                description: (group.d.windows ? qsTr("Windows and your files stay. %1 of free space will be used.") : qsTr("What is on the disk stays. %1 of free space will be used.")).arg(Installer.extent(group.d.is_vacant ?? 0))
                clickable: true; pickedOnes: !!destination.option && destination.option.disk === group.d.id && destination.option.method === "vacant"
                onTapped: destination.chosenCount(group.d.id, "vacant")
            }
            CardRow {
                visible: group.d.entire === ""
                character: "disk"; label: group.d.blank ? qsTr("Use the whole disk") : qsTr("Erase the disk and use all of it")
                description: group.d.blank ? qsTr("The disk is empty.") : qsTr("Everything on it will be gone for good. Now there is: %1.").arg(group.contentsSummary)
                clickable: true; pickedOnes: !!destination.option && destination.option.disk === group.d.id && destination.option.method === "entire"
                onTapped: destination.chosenCount(group.d.id, "entire")
            }
            Explanation { visible: !!group.d.entire; headline: qsTr("This disk can't be used"); text: destination.reason(group.d) }
            Explanation {
                visible: !group.d.entire && !!group.d.windows && group.d.vacant === "low-spots"
                headline: qsTr("Do you want to keep Windows?")
                text: (Installer.fromFlashDrive ? qsTr("Make room for the system first. In Windows open Disk Management, shrink drive C by at least %1 and start from the flash drive again.") : qsTr("Make room for the system first. In Windows open Disk Management, shrink drive C by at least %1 and come back here.")).arg(Installer.extent(43e9))
            }
            Explanation {
                visible: !group.d.entire && group.d.vacant === "differs-linux"
                headline: qsTr("Do you want to keep %1?").arg(group.contentsSummary)
                text: qsTr("There is already a Linux on this disk and it would stop starting. Use another disk for the system.")
            }
        }
    }
}
