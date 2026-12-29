// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// After booting from the flash drive: install or try, full screen without the desktop
Stage {
    id: window
    title: qsTr("Install on this computer")
    property bool installing: Installer.startsInWizard
    wide: installing
    contentHeight: welcome.height
    showsEdges: Installer.status === "assignment"
    exitCharacter: "turnOff"; exitText: qsTr("Turn off")
    onExit: Installer.turnOff()
    onClosing: u => u.accepted = false

    Welcome {
        id: welcome
        small: window.small
        visible: !window.installing
        x: window.margin; y: Tokens.space7; width: parent.width - 2 * x
        note: qsTr("The system is still running from the flash drive.")
        first: ({ character: "downloads", label: qsTr("Install"), description: qsTr("Put it on this computer") })
        second: ({ character: "screen", label: qsTr("Try it first"), description: qsTr("Nothing on the computer changes") })
        onFirstChosen: window.installing = true
        onSecondChosen: Installer.tryOut()
    }
    Wizard {
        anchors { fill: parent; topMargin: window.edge }
        visible: window.installing
        canLeave: true
        onLeave: window.installing = false
    }
}
