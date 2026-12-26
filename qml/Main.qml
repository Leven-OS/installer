// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// One question per step; nothing is written until the summary is confirmed
AppWindow {
    id: window
    title: qsTr("Install on this computer")
    defaults: Qt.size(720, 560)
    minimumWidth: 560; minimumHeight: 440
    visible: true
    property int step: 0
    readonly property int latest: 3
    property var option: null
    readonly property var disk: option ? Installer.drives.find(d => d.id === option.disk) : null
    readonly property bool isEntering: Installer.status === "assignment"
    readonly property bool canContinue: step === 0 ? language.done : step === 1 ? disk !== undefined && disk !== null : step === 2 ? who.done : summary.confirmed
    function further() {
        if (!canContinue || !isEntering) return
        if (step < latest) { step++; return }
        Installer.install({ disk: option.disk, fingerprint: disk.fingerprint, method: option.method, name: who.name, account: who.account, secret: who.secret, computer: who.computer,
                                keyboard: Keyboard.picked.map(k => k.id), timezone: language.timezone })
    }
    onStepChanged: { side.contentY = 0; if (step === 2) who.takeFocus() }
    onClosing: u => { if (Installer.status === "is_running") u.accepted = false }

    CardPage {
        id: side
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: footer.top }
        headline: !window.isEntering ? "" : window.step === 0 ? qsTr("Language and keyboard") : window.step === 1 ? qsTr("Where to install") : window.step === 2 ? qsTr("Who will use the computer") : qsTr("Is everything right?")
        LanguageAndKeyboard { id: language; visible: window.isEntering && window.step === 0; onConfirmed: window.further() }
        Destination { visible: window.isEntering && window.step === 1; option: window.option; onChosenCount: (disk, method) => window.option = { disk: disk, method: method } }
        Who { id: who; visible: window.isEntering && window.step === 2; onConfirmed: window.further() }
        Summary { id: summary; visible: window.isEntering && window.step === 3; disk: window.disk ?? null; method: window.option ? window.option.method : ""; name: who.name }
    }
    Progress { anchors.fill: parent; visible: !window.isEntering; besideWindows: !!window.option && window.option.method === "vacant"; onAgain: { window.step = 1; window.option = null; Installer.backToRequest() } }
    Item {
        id: footer
        visible: window.isEntering
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: visible ? Tokens.sizeControl + 2 * Tokens.space4 : 0
        TextButton { visible: window.step > 0; x: side.margin; y: Tokens.space4; text: qsTr("Back"); onTapped: window.step-- }
        TextButton {
            anchors { right: parent.right; rightMargin: side.margin }
            y: Tokens.space4; least: 120
            readonly property bool erases: window.step === window.latest && !!window.option && window.option.method === "entire" && !!window.disk && !window.disk.blank
            enabled: window.canContinue
            main: !erases; dangerous: erases
            text: window.step < window.latest ? qsTr("Continue") : erases ? qsTr("Erase the disk and install") : qsTr("Install")
            onTapped: window.further()
        }
    }
}
