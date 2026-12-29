// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// One question per step; nothing is written until the summary is confirmed
Item {
    id: wizard
    property int step: 0
    readonly property int latest: 3
    // Back on the first step leads out of the wizard
    property bool canLeave: false
    signal leave()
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
    onStepChanged: { side.toTop(); if (step === 2) who.takeFocus() }

    Steps {
        id: side
        anchors.fill: parent
        readonly property bool erases: wizard.step === wizard.latest && !!wizard.option && wizard.option.method === "entire" && !!wizard.disk && !wizard.disk.blank
        headline: !wizard.isEntering ? "" : wizard.step === 0 ? qsTr("Language and keyboard") : wizard.step === 1 ? qsTr("Where to install") : wizard.step === 2 ? qsTr("Who will use the computer") : qsTr("Is everything right?")
        footerShown: wizard.isEntering
        canGoBack: wizard.step > 0 || wizard.canLeave
        canContinue: wizard.canContinue
        dangerous: erases
        continueText: wizard.step < wizard.latest ? qsTr("Continue") : erases ? qsTr("Erase the disk and install") : qsTr("Install")
        onBack: wizard.step > 0 ? wizard.step-- : wizard.leave()
        onFurther: wizard.further()
        LanguageAndKeyboard { id: language; visible: wizard.isEntering && wizard.step === 0; onConfirmed: wizard.further() }
        Destination { visible: wizard.isEntering && wizard.step === 1; option: wizard.option; onChosenCount: (disk, method) => wizard.option = { disk: disk, method: method } }
        Who { id: who; visible: wizard.isEntering && wizard.step === 2; onConfirmed: wizard.further() }
        Summary { id: summary; visible: wizard.isEntering && wizard.step === 3; disk: wizard.disk ?? null; method: wizard.option ? wizard.option.method : ""; name: who.name }
    }
    Progress { anchors.fill: parent; visible: !wizard.isEntering; besideWindows: !!wizard.option && wizard.option.method === "vacant"; onAgain: { wizard.step = 1; wizard.option = null; Installer.backToRequest() } }
}
