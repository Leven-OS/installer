// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#include "installer.h"
#include "bus.h"
#include <QCoreApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <grp.h>
#include <pwd.h>
using namespace Qt::StringLiterals;

static const Bus::Goal UPower{u"org.freedesktop.UPower"_s, u"/org/freedesktop/UPower"_s, u"org.freedesktop.UPower"_s};

Installer::Installer(QObject *parent) : QObject(parent)
{
    load();
    Bus::watch(this, UPower.service, [this](bool) { loadPower(); });
    QDBusConnection::systemBus().connect(UPower.service, UPower.path, u"org.freedesktop.DBus.Properties"_s, u"PropertiesChanged"_s, this, SLOT(loadPower()));
}

void Installer::loadPower()
{
    Bus::read(this, UPower, [this](const QVariantMap &v, bool) { m_onBattery = v[u"OnBattery"_s].toBool(); Q_EMIT powerChanged(); });
}

QProcess *Installer::helper(const QString &co)
{
    auto *p = new QProcess(this);
    connect(p, &QProcess::finished, p, &QObject::deleteLater);
    // Tests substitute their own helper that does not touch disks
    const QString test = qEnvironmentVariable("LEVEN_INSTALLER_HELPER");
    if (test.isEmpty()) {
        p->setProgram(u"pkexec"_s);
        p->setArguments({u"/usr/lib/leven-installer/leven-installer-helper"_s, co});
    } else {
        p->setProgram(test);
        p->setArguments({co});
    }
    return p;
}

QVariantList Installer::languages()
{
    return {QVariantMap{{u"id"_s, u"cs_CZ"_s}, {u"label"_s, u"Čeština"_s}}, QVariantMap{{u"id"_s, u"en_US"_s}, {u"label"_s, u"English"_s}}};
}

QString Installer::language() { return QLocale().language() == QLocale::Czech ? u"cs_CZ"_s : u"en_US"_s; }

void Installer::changeLanguage(const QString &id)
{
    QProcess p;
    p.setProgram(QCoreApplication::applicationFilePath());
    auto desktop = QProcessEnvironment::systemEnvironment();
    for (const auto &differs : desktop.keys())
        if (differs.startsWith("LC_"_L1))
            desktop.remove(differs);
    desktop.insert(u"LANG"_s, id + u".UTF-8"_s);
    desktop.insert(u"LANGUAGE"_s, id.section(u'_', 0, 0));
    p.setProcessEnvironment(desktop);
    if (p.startDetached())
        QCoreApplication::quit();
}

void Installer::load()
{
    auto *p = helper(u"drives"_s);
    connect(p, &QProcess::finished, this, [this, p] {
        const auto o = QJsonDocument::fromJson(p->readAllStandardOutput()).object();
        m_drives = o["drives"_L1].toVariant().toList();
        m_uefi = o["uefi"_L1].toBool(true);
        m_loaded = true;
        Q_EMIT changed();
    });
    connect(p, &QProcess::errorOccurred, this, [this](QProcess::ProcessError e) {
        if (e != QProcess::FailedToStart)
            return;
        m_loaded = true;
        Q_EMIT changed();
    });
    p->start();
}

void Installer::install(const QVariantMap &assignment)
{
    if (m_status == "is_running"_L1)
        return;
    QVariantMap z = assignment;
    z[u"language"_s] = language() + u".UTF-8"_s;
    m_status = u"is_running"_s;
    m_ratio = 0;
    m_step.clear();
    m_error.clear();
    Q_EMIT changed();
    Q_EMIT progressed();
    auto *p = helper(u"install"_s);
    connect(p, &QProcess::readyReadStandardOutput, this, [this, p] {
        while (p->canReadLine())
            line(p->readLine());
    });
    const auto end = [this](bool ok) {
        if (m_status != "is_running"_L1)
            return;
        m_status = ok ? u"done"_s : u"error"_s;
        Q_EMIT changed();
    };
    connect(p, &QProcess::finished, this, [this, p, end](int code, QProcess::ExitStatus how) {
        while (p->bytesAvailable())
            line(p->readLine());
        // Done only if the helper says so, a silent exit is an error
        end(how == QProcess::NormalExit && code == 0 && m_step == "done"_L1);
    });
    connect(p, &QProcess::errorOccurred, this, [end](QProcess::ProcessError e) { if (e == QProcess::FailedToStart) end(false); });
    p->start();
    // Password goes via stdin, arguments are visible in the process list
    p->write(QJsonDocument::fromVariant(z).toJson(QJsonDocument::Compact));
    p->closeWriteChannel();
}

void Installer::line(const QByteArray &r)
{
    const auto o = QJsonDocument::fromJson(r).object();
    if (o.contains("error"_L1)) {
        m_error = o["error"_L1].toString();
        qWarning("instalace: %s", qPrintable(m_error));
    } else if (o.contains("ratio"_L1)) {
        m_ratio = o["ratio"_L1].toDouble();
        m_step = o["step"_L1].toString();
        Q_EMIT progressed();
    }
}

void Installer::backToRequest()
{
    m_status = u"assignment"_s;
    m_loaded = false;
    m_drives.clear();
    Q_EMIT changed();
    load();
}

void Installer::reboot()
{
    auto m = QDBusMessage::createMethodCall(u"org.freedesktop.login1"_s, u"/org/freedesktop/login1"_s, u"org.freedesktop.login1.Manager"_s, u"Reboot"_s);
    m << true;
    QDBusConnection::systemBus().asyncCall(m);
}

QString Installer::account(const QString &name)
{
    QString v;
    const QString first = name.trimmed().section(u' ', 0, 0).toLower().normalized(QString::NormalizationForm_D);
    for (const QChar c : first)
        if ((c >= u'a' && c <= u'z') || (!v.isEmpty() && c >= u'0' && c <= u'9'))
            v += c;
    v = v.left(24);
    if (v.isEmpty())
        v = u"person"_s;
    return accountVacant(v) ? v : v + u'1';
}

bool Installer::accountVacant(const QString &account)
{
    // A group without an account also blocks the name (users, staff)
    const auto isSystem = [](unsigned number) { return number < 1000 || number >= 60000; };
    const passwd *p = getpwnam(account.toLatin1().constData());
    const group *g = getgrnam(account.toLatin1().constData());
    return !(p && isSystem(p->pw_uid)) && !(g && isSystem(g->gr_gid));
}

QString Installer::extent(double b)
{
    return QLocale().formattedDataSize(qint64(b), b >= 1e12 ? 1 : 0, QLocale::DataSizeSIFormat);
}
