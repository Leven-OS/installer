// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// The wizard as a window inside the live desktop
AppWindow {
    title: qsTr("Install on this computer")
    defaults: Qt.size(720, 560)
    minimumWidth: 560; minimumHeight: 440
    visible: true
    onClosing: u => { if (Installer.status === "is_running") u.accepted = false }
    Wizard { anchors.fill: parent }
}
