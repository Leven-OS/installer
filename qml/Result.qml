// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import Design

// What is happening or how it ended: glyph, name, one sentence, and a bar or buttons
Column {
    id: result
    property string character
    property bool fault: false
    property string headline
    property string text
    // Below zero there is no bar
    property real ratio: -1
    default property alias buttons: series.data
    width: Math.min(420, parent.width - 2 * Tokens.space5); spacing: Tokens.space4
    Character { anchors.horizontalCenter: parent.horizontalCenter; visible: result.character !== ""; name: result.character || "info"; extent: 40; tint: result.fault ? Tokens.error : Tokens.accent }
    TextLabel { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; styleName: "big"; text: result.headline }
    TextLabel { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: Tokens.text2; text: result.text }
    Indicator { visible: result.ratio >= 0; ratio: Math.max(0, result.ratio) }
    Row { id: series; anchors.horizontalCenter: parent.horizontalCenter; spacing: Tokens.space2 }
}
