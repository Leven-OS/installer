// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <QObject>
#include <QProcess>
#include <QVariantMap>

// Bridge between the window and the disk helper; decides nothing about disks
class Installer : public QObject
{
    Q_OBJECT
    // id, label, extent, is_vacant, windows, bitlocker, linux, blank, entire, vacant (empty = ok)
    Q_PROPERTY(QVariantList drives READ drives NOTIFY changed)
    Q_PROPERTY(bool loaded READ loaded NOTIFY changed)
    Q_PROPERTY(bool uefi READ uefi NOTIFY changed)
    // Languages the system is translated into: id, label
    Q_PROPERTY(QVariantList languages READ languages CONSTANT)
    Q_PROPERTY(QString language READ language CONSTANT)
    // The launcher shows the same questions from a running Windows or Linux
    Q_PROPERTY(bool fromFlashDrive READ fromFlashDrive CONSTANT)
    // Full-screen setup after booting from the flash drive
    Q_PROPERTY(bool startsInWizard READ startsInWizard CONSTANT)
    Q_PROPERTY(bool largeText READ largeText CONSTANT)
    Q_PROPERTY(bool batteryPowered MEMBER m_onBattery NOTIFY powerChanged)
    Q_PROPERTY(QString status READ status NOTIFY changed)
    Q_PROPERTY(double ratio READ ratio NOTIFY progressed)
    Q_PROPERTY(QString step READ step NOTIFY progressed)
    Q_PROPERTY(QString error READ error NOTIFY changed)
public:
    explicit Installer(QObject *parent = nullptr);
    QVariantList drives() const { return m_drives; }
    static QVariantList languages();
    static QString language();
    // Texts load at startup, so the window restarts in the new language
    Q_INVOKABLE static void changeLanguage(const QString &id);
    Q_INVOKABLE static void changeSize(bool larger, bool inWizard);
    static bool fromFlashDrive() { return true; }
    static bool startsInWizard();
    static bool largeText();
    // Leaves setup for the live desktop
    Q_INVOKABLE static void tryOut();
    Q_INVOKABLE static void turnOff();
    bool loaded() const { return m_loaded; }
    bool uefi() const { return m_uefi; }
    QString status() const { return m_status; }
    double ratio() const { return m_ratio; }
    QString step() const { return m_step; }
    QString error() const { return m_error; }
    Q_INVOKABLE void load();
    Q_INVOKABLE void install(const QVariantMap &assignment);
    Q_INVOKABLE void backToRequest();
    Q_INVOKABLE void reboot();
    // Account name from full name: "Jane Novak" → jane
    Q_INVOKABLE static QString account(const QString &name);
    Q_INVOKABLE static bool accountVacant(const QString &account);
    Q_INVOKABLE static QString extent(double byte_count);
Q_SIGNALS:
    void powerChanged();
    void changed();
    void progressed();
private Q_SLOTS:
    void loadPower();
private:
    QProcess *helper(const QString &co);
    void line(const QByteArray &r);
    QVariantList m_drives;
    bool m_onBattery = false, m_loaded = false, m_uefi = true;
    QString m_status = QStringLiteral("assignment"), m_step, m_error;
    double m_ratio = 0;
};
