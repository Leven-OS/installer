// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#include "launcher.h"
#include "launches.h"
#include <QTranslator>
using namespace Qt::StringLiterals;

static char **s_arguments;

int main(int argc, char **argv)
{
    s_arguments = argv;
    return runApp(argc, argv, "launcher", "LauncherApp", [](QApplication &app, QQmlApplicationEngine &) {
        // The shared pages keep their sentences in the installer
        auto *shared = new QTranslator(&app);
        if (shared->load(QLocale(), u"installer"_s, u"_"_s, u":/translations"_s))
            app.installTranslator(shared);
        qmlRegisterSingletonInstance("InstallerApp.Core", 1, 0, "Installer", new Launcher(&app));
    }, [] {
        for (char **a = s_arguments; *a && a[1]; ++a)
            if (qstrcmp(*a, "--language") == 0)
                QLocale::setDefault(QLocale(QString::fromLatin1(a[1])));
    });
}
