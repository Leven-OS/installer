// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// Which flash drive to turn into the installer; erasing it needs a separate yes
Column {
    id: sticks
    property string chosen
    readonly property var stick: Installer.sticks.find(s => s.id + s.fingerprint === chosen) ?? null
    readonly property bool confirmed: !!stick && erase.is_on
    onStickChanged: erase.is_on = false
    width: parent ? parent.width : 0
    Timer { interval: 2000; repeat: true; triggeredOnStart: true; running: sticks.visible; onTriggered: Installer.loadSticks() }
    Group {
        first: true
        Explanation { visible: Installer.sticks.length === 0; headline: qsTr("Plug in a flash drive for at least 8 GB"); text: qsTr("It will show up here by itself. External disks aren't offered, so that nobody erases their backups by mistake.") }
        Repeater {
            model: Installer.sticks.length
            CardRow {
                required property int index
                readonly property var d: Installer.sticks[index] ?? ({})
                character: "disk"
                label: (d.label || qsTr("Flash drive")) + ", " + Installer.extent(d.extent ?? 0)
                description: (d.names ?? []).length ? qsTr("Now it is called %1.").arg(d.names.join(", ")) : ""
                clickable: true; pickedOnes: !!sticks.stick && sticks.stick.id === d.id
                onTapped: sticks.chosen = d.id + d.fingerprint
            }
        }
    }
    Group {
        visible: !!sticks.stick
        SwitcherRow { id: erase; label: qsTr("Everything on the flash drive can be erased"); description: qsTr("It can't be undone."); onChange: yes => is_on = yes }
    }
    Group {
        CardRow {
            character: "downloads"; label: qsTr("Without a flash drive now"); description: qsTr("The file %1 stays in the Downloads folder.").arg(Installer.file)
            TextButton { text: qsTr("Show the file"); onTapped: Installer.showFile() }
        }
    }
}
