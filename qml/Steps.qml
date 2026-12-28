// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design

// One page of questions with Back and Continue below it
Item {
    id: steps
    property string headline
    default property alias contents: side.contents
    property bool footerShown: true
    property bool canGoBack: true
    property bool canContinue: true
    property string continueText: qsTr("Continue")
    property bool dangerous: false
    signal back()
    signal further()
    function toTop() { side.contentY = 0 }
    CardPage {
        id: side
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: footer.top }
        headline: steps.headline
    }
    Item {
        id: footer
        visible: steps.footerShown
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: visible ? Tokens.sizeControl + 2 * Tokens.space4 : 0
        TextButton { visible: steps.canGoBack; x: side.margin; y: Tokens.space4; text: qsTr("Back"); onTapped: steps.back() }
        TextButton {
            anchors { right: parent.right; rightMargin: side.margin }
            y: Tokens.space4; least: 120
            enabled: steps.canContinue
            main: !steps.dangerous; dangerous: steps.dangerous
            text: steps.continueText
            onTapped: steps.further()
        }
    }
}
