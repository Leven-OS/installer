// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#include "launches.h"
#include "installer.h"
#include "language/time.h"
#include "language/keyboard.h"
#include <algorithm>

int main(int argc, char **argv)
{
    const bool setup = std::any_of(argv + 1, argv + argc, [](const char *a) { return qstrcmp(a, "--setup") == 0; });
    return runApp(argc, argv, "installer", "InstallerApp", [](QApplication &app, QQmlApplicationEngine &) {
        qmlRegisterSingletonInstance("InstallerApp.Core", 1, 0, "Installer", new Installer(&app));
        qmlRegisterSingletonInstance("InstallerApp.Core", 1, 0, "Keyboard", new Keyboard(&app));
        qmlRegisterSingletonInstance("InstallerApp.Core", 1, 0, "Cas", new Cas(&app));
    }, nullptr, setup ? "Setup" : "Main");
}
