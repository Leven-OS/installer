// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

Column {
    id: who
    readonly property string name: pole.text.trim()
    readonly property string secret: first.text
    readonly property string account: accountField.text || Installer.account(name)
    readonly property string computer: computerField.text || account + "-pc"
    readonly property bool accountValid: /^[a-z][a-z0-9_-]{0,30}$/.test(account) && Installer.accountVacant(account)
    readonly property bool computerValid: /^[A-Za-z0-9][A-Za-z0-9-]{0,62}$/.test(computer)
    readonly property bool labelValid: name !== "" && !/[:,=]/.test(name)
    readonly property bool done: labelValid && secret !== "" && secondField.text === secret && accountValid && computerValid
    property bool vice: false
    signal confirmed()
    function takeFocus() { pole.pole.takeFocus() }
    width: parent ? parent.width : 0
    Group {
        first: true
        FieldRow { id: pole; label: qsTr("Your name"); hint: qsTr("Jane Smith"); error: who.name !== "" && !who.labelValid ? qsTr("Leave out colons, commas and equals signs.") : ""; onConfirmed: first.takeFocus() }
        CardRow { label: qsTr("Password"); PasswordField { id: first; width: 280; anchors.verticalCenter: parent.verticalCenter; readerLabel: qsTr("Password"); onConfirmed: secondField.takeFocus() } }
        CardRow {
            label: qsTr("Password once more")
            PasswordField { id: secondField; width: 280; anchors.verticalCenter: parent.verticalCenter; readerLabel: qsTr("Password once more"); error: text !== "" && !first.text.startsWith(text); onConfirmed: who.confirmed() }
        }
    }
    Group {
        CardRow { visible: !who.vice; prominent: false; clickable: true; label: qsTr("Name of the account and computer"); value: who.name ? who.account + ", " + who.computer : ""; onTapped: who.vice = true }
        FieldRow { id: accountField; visible: who.vice; label: qsTr("Account name"); hint: who.account; error: who.accountValid ? "" : !Installer.accountVacant(who.account) ? qsTr("The system uses this name itself. Choose another one.") : qsTr("Only small letters without accents, digits, - and _.") }
        FieldRow { id: computerField; visible: who.vice; label: qsTr("Computer name"); description: qsTr("Other devices on the network will see it."); hint: who.computer; error: who.computerValid ? "" : qsTr("Only letters without accents, digits and -.") }
    }
}
