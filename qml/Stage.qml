// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import Design
import Design.Core
import InstallerApp.Core

// Stage of the setup from the flash drive (full screen) and of the launcher in Windows and Linux (a window)
Window {
    id: stage
    default property alias contents: panel.data
    property bool windowed: false
    // The wizard needs more room than the first question
    property bool wide: false
    property real contentHeight: 0
    // Language, accessibility and the way out along the edges
    property bool showsLanguage: !wide
    property bool showsEdges: true
    property string exitCharacter
    property string exitText
    signal exit()
    readonly property bool narrow: width < 640
    readonly property bool small: height < 640 || width < 1100
    readonly property int edge: height < 560 ? Tokens.space3 : Tokens.space5
    readonly property int margin: narrow ? Tokens.space4 : Tokens.space7
    property bool accessibilityOpen: false
    visible: true
    visibility: windowed ? Window.Windowed : Window.FullScreen
    // Room for the title bar and the taskbar
    width: Math.min(960, Screen.desktopAvailableWidth - 2 * Tokens.space5)
    height: Math.min(720, Screen.desktopAvailableHeight - 2 * Tokens.space7)
    minimumWidth: windowed ? Math.min(640, width) : 0
    minimumHeight: windowed ? Math.min(520, height) : 0
    color: Tokens.underWallpaper

    Backdrop { id: backdrop; anchors.fill: parent }
    MouseArea { anchors.fill: parent; onClicked: stage.accessibilityOpen = false }

    Sheet {
        id: panel
        background_mode: backdrop.blurred
        shadow: true
        // Room for the corner buttons above and below
        readonly property int room: stage.height - 2 * (Tokens.sizeControl + 2 * stage.edge)
        width: Math.min(stage.width - 2 * stage.edge, stage.wide ? 760 : 2 * (stage.small ? 224 : 264) + Tokens.space4 + 2 * Tokens.space7)
        height: stage.wide ? Math.min(room, 680) : Math.min(room, stage.contentHeight + 2 * Tokens.space7)
        anchors.centerIn: parent
    }

    TextButton {
        anchors { right: parent.right; top: parent.top; margins: stage.edge }
        visible: stage.showsLanguage
        backdrop: Tokens.panel
        text: (Installer.languages.find(l => l.id === Installer.language) ?? { label: "" }).label
        onTapped: languages.open_up()
    }
    TextButton {
        id: accessibility
        anchors { left: parent.left; bottom: parent.bottom; margins: stage.edge }
        visible: stage.showsEdges
        backdrop: Tokens.panel
        character: "accessibility"; text: qsTr("Accessibility")
        onTapped: stage.accessibilityOpen = !stage.accessibilityOpen
    }
    TextButton {
        anchors { right: parent.right; bottom: parent.bottom; margins: stage.edge }
        visible: stage.showsEdges
        backdrop: Tokens.panel
        character: stage.exitCharacter; text: stage.exitText
        onTapped: stage.exit()
    }
    Options {
        visible: stage.accessibilityOpen
        color: Qt.alpha(Tokens.overlay, 1)
        x: stage.edge; y: accessibility.y - height - Tokens.space2
        entries: [
            { text: qsTr("Larger text"), description: qsTr("Bigger letters and buttons"), character: "searchField", is_on: Installer.largeText, action: () => Installer.changeSize(!Installer.largeText, stage.wide) },
            { text: qsTr("Higher contrast"), description: qsTr("Solid background behind text"), character: "design", is_on: Settings.contrast, action: () => Settings.apply("contrast", !Settings.contrast) }
        ]
    }
    SelectionList { id: languages; headline: qsTr("Language"); entries: Installer.languages; chosenItem: Installer.language; onChosenCount: id => Installer.changeLanguage(id) }
}
