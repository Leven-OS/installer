// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design

// First screen: one or two large answers, the first is the recommended one
Column {
    id: welcome
    property string note
    // character, label, description
    property var first: ({})
    property var second: null
    signal firstChosen()
    signal secondChosen()
    property bool small: false
    readonly property int tileWidth: small ? 224 : 264
    readonly property int tileHeight: small ? 156 : 176
    readonly property bool stacked: width < 2 * tileWidth + Tokens.space4
    spacing: Tokens.space6
    onVisibleChanged: if (visible) firstTile.forceActiveFocus()
    Component.onCompleted: firstTile.forceActiveFocus()
    Column {
        width: parent.width; spacing: Tokens.space2
        TextLabel { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; styleName: "docTitle"; text: qsTr("Welcome to Leven OS") }
        TextLabel { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: Tokens.text2; text: welcome.note }
    }
    Grid {
        anchors.horizontalCenter: parent.horizontalCenter
        columns: welcome.stacked || !welcome.second ? 1 : 2; spacing: Tokens.space4
        BigButton {
            id: firstTile
            width: welcome.tileWidth; least: welcome.tileHeight
            main: true; character: welcome.first.character; label: welcome.first.label; description: welcome.first.description
            KeyNavigation.right: secondTile; KeyNavigation.down: secondTile
            onTapped: welcome.firstChosen()
        }
        BigButton {
            id: secondTile
            visible: !!welcome.second
            width: welcome.tileWidth; least: welcome.tileHeight
            character: welcome.second?.character ?? ""; label: welcome.second?.label ?? ""; description: welcome.second?.description ?? ""
            KeyNavigation.left: firstTile; KeyNavigation.up: firstTile
            onTapped: welcome.secondChosen()
        }
    }
}
