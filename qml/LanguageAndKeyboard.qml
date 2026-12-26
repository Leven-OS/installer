// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// Keyboard applies at once, to try it before typing a password
Column {
    id: options
    // The time zone does not change in the live system, only the installed one gets it
    property string timezone: Cas.timezone
    readonly property bool done: timezone !== "" && Keyboard.picked.length > 0
    signal confirmed()
    width: parent ? parent.width : 0
    Group {
        first: true
        SelectionRow { label: qsTr("Language"); entries: Installer.languages; picked: Installer.language; onChosenCount: id => Installer.changeLanguage(id) }
        SelectionRow {
            label: qsTr("Time zone"); enabled: entries.length > 0
            entries: Cas.timezones; picked: options.timezone; onChosenCount: id => options.timezone = id
        }
    }
    Group {
        Notice { text: Keyboard.error; onClosed: Keyboard.closeError() }
        SelectionRow {
            readonly property var first: Keyboard.picked[0] ?? ({})
            label: qsTr("Keyboard"); enabled: entries.length > 0
            entries: Keyboard.allLayouts; picked: first.id ?? ""; valueTitle: first.label ?? ""; onChosenCount: id => Keyboard.selection(id)
        }
        FieldRow { label: qsTr("Try it"); description: qsTr("You will type your password on it."); hint: qsTr("Type something here"); onConfirmed: options.confirmed() }
    }
}
