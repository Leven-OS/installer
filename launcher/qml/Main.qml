// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design
import InstallerApp.Core

// Started in Windows or another Linux: checks the computer, downloads the system, says what to do next
Stage {
    id: window
    windowed: true
    title: qsTr("Install Leven OS")
    // welcome, destination, summary, download, done, or with writing: stick, writing, ready
    property string page: "welcome"
    property var option: null
    readonly property var disk: option ? Installer.drives.find(d => d.id === option.disk) ?? null : null
    readonly property bool beside: !!option && option.method === "vacant"
    wide: page !== "welcome"
    contentHeight: welcome.height
    showsLanguage: page === "welcome"
    showsEdges: page !== "download" && page !== "writing"
    exitCharacter: "closeAction"; exitText: qsTr("Close")
    onExit: close()
    onClosing: Installer.cancel()
    function download() { page = "download"; Installer.download() }
    function further() {
        if (page === "done") Installer.showFile()
        else if (page === "ready") close()
        else if (page === "stick") { const s = sticks.stick; page = "writing"; Installer.writeStick(s.id, s.fingerprint) }
        else if (!Installer.released) page = "welcome"
        else if (page === "destination" && disk) page = "summary"
        else download()
    }
    function stopWriting() { sticks.chosen = ""; page = "stick"; Installer.stopWriting() }
    onPageChanged: steps.toTop()
    Connections {
        target: Installer
        function onChanged() {
            if (window.page === "download" && Installer.status === "saved") window.page = Installer.writes ? "stick" : "done"
            else if (window.page === "stick" && Installer.sticksUnavailable) window.page = "done"
            else if (window.page === "writing" && Installer.status === "written") window.page = "ready"
        }
    }
    Shortcut {
        sequence: "Escape"
        onActivated: if (window.page === "download") { Installer.cancel(); window.page = "welcome" } else if (window.page === "writing") window.stopWriting(); else if (window.page === "welcome" || window.page === "ready") window.close(); else steps.back()
    }

    Welcome {
        id: welcome
        small: window.small
        visible: window.page === "welcome"
        x: window.margin; y: Tokens.space7; width: parent.width - 2 * x
        note: Installer.released ? qsTr("For the installation you will need a flash drive for at least 8 GB.") : qsTr("It isn't out yet, but you can already check whether it fits this computer.")
        first: Installer.released ? { character: "downloads", label: qsTr("Install"), description: qsTr("Put it on this computer") }
                                  : { character: "disk", label: qsTr("Check this computer"), description: qsTr("Nothing on the computer changes") }
        second: Installer.released ? { character: "disk", label: Installer.writes ? qsTr("Create a flash drive") : qsTr("Download only"), description: Installer.writes ? qsTr("For another computer or for later") : qsTr("For a flash drive or another computer") } : null
        onFirstChosen: { window.option = null; Installer.load(); window.page = "destination" }
        onSecondChosen: { window.option = null; window.download() }
    }
    Steps {
        id: steps
        anchors { fill: parent; topMargin: window.edge }
        visible: ["destination", "summary", "done", "stick", "ready"].includes(window.page)
        headline: window.page === "destination" ? qsTr("Where to install") : window.page === "summary" ? qsTr("Is everything right?") : window.page === "stick" ? qsTr("Create the installation flash drive") : window.page === "ready" ? qsTr("The flash drive is ready") : qsTr("Leven OS is downloaded and checked")
        canGoBack: !["done", "stick", "ready"].includes(window.page)
        dangerous: window.page === "stick"
        canContinue: window.page === "destination" ? !Installer.released || !!window.disk || Installer.unreadable : window.page === "summary" ? summary.confirmed : window.page === "stick" ? sticks.confirmed : true
        continueText: window.page === "done" ? qsTr("Show the file") : window.page === "stick" ? qsTr("Erase and create") : window.page === "ready" ? qsTr("Done") : window.page === "summary" ? qsTr("Download") : Installer.released ? qsTr("Continue") : qsTr("Done")
        onBack: window.page = window.page === "summary" ? "destination" : "welcome"
        onFurther: window.further()
        Group {
            visible: window.page === "destination" && Installer.loaded && Installer.unreadable; first: true
            Explanation { headline: qsTr("The disks can't be checked from here"); text: qsTr("It isn't a fault of the computer. The installer on the flash drive will check them before anything changes.") }
        }
        Destination {
            visible: window.page === "destination" && !Installer.unreadable
            option: window.option
            onChosenCount: (disk, method) => window.option = { disk: disk, method: method }
        }
        Summary { id: summary; visible: window.page === "summary"; disk: window.disk; method: window.option ? window.option.method : "" }
        Sticks { id: sticks; visible: window.page === "stick" }
        FlashDrive { visible: window.page === "done" || window.page === "ready"; written: window.page === "ready"; choice: !window.disk ? "" : window.beside ? (window.disk.windows ? "windows" : "vacant") : "entire" }
    }
    Result {
        anchors.centerIn: parent
        visible: window.page === "download"
        character: Installer.status === "error" ? "warnings" : ""
        fault: true
        headline: Installer.status === "error" ? qsTr("The download didn't work") : Installer.status === "checking" ? qsTr("Checking Leven OS") : qsTr("Downloading Leven OS")
        text: Installer.status !== "error" ? (Installer.total > 0 ? qsTr("%1 of %2").arg(Installer.extent(Installer.done)).arg(Installer.extent(Installer.total)) : qsTr("Asking for the newest version."))
            : Installer.error === "spot" ? qsTr("There isn't enough space in the Downloads folder, %1 is needed.").arg(Installer.extent(Installer.total))
            : Installer.error === "write" ? qsTr("The file can't be saved to the Downloads folder.")
            : Installer.error === "exists" ? qsTr("There is a different file named %1 in the Downloads folder. Move it elsewhere or delete it.").arg(Installer.file)
            : Installer.error === "network" ? qsTr("The internet connection failed. What is downloaded so far isn't lost.")
            : qsTr("The file isn't what we published, so it was removed. Your computer is as it was.")
        ratio: Installer.status === "error" ? -1 : Installer.total > 0 ? Installer.done / Installer.total : 0
        TextButton { text: qsTr("Cancel"); onTapped: { Installer.cancel(); window.page = "welcome" } }
        TextButton { visible: Installer.status === "error"; main: true; text: Installer.error === "network" ? qsTr("Continue") : qsTr("Try again"); onTapped: Installer.download() }
    }
    Result {
        anchors.centerIn: parent
        visible: window.page === "writing"
        character: Installer.status === "error" ? "warnings" : ""
        fault: true
        headline: Installer.status === "error" ? qsTr("The flash drive wasn't made") : Installer.status === "verifying" ? qsTr("Checking the flash drive") : qsTr("Creating the flash drive")
        text: Installer.status !== "error" ? qsTr("Don't unplug the flash drive. %1 of %2").arg(Installer.extent(Installer.done)).arg(Installer.extent(Installer.total))
            : Installer.error === "stick-denied" ? qsTr("The system didn't allow writing to the flash drive. Nothing on it was changed.")
            : Installer.error === "stick-gone" ? qsTr("The flash drive has changed or is unplugged. Nothing was erased, choose again.")
            : Installer.error === "stick-inUse" ? qsTr("Something from the flash drive is open right now. Close it and try again. Nothing on it was changed.")
            : Installer.error === "stick-verify" ? qsTr("What was written can't be read back correctly. The flash drive is probably faulty, use another one.")
            : qsTr("Writing stopped halfway. Plug the flash drive in again and try once more, or use another one.")
        ratio: Installer.status === "error" ? -1 : Installer.total > 0 ? Installer.done / Installer.total : 0
        TextButton { text: Installer.status === "error" ? qsTr("Choose again") : qsTr("Cancel"); onTapped: window.stopWriting() }
    }
}
