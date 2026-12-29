// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once
#include <QCryptographicHash>
#include <QFile>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QObject>
#include <QPointer>
#include <QProcess>
#include <QVariantMap>
#include <functional>

// The launcher's side of the shared questions; reads disks through the Rust helper and downloads the system
class Launcher : public QObject
{
    Q_OBJECT
    // Same names as Installer has, the shared pages do not know which of them they talk to
    Q_PROPERTY(QVariantList drives MEMBER m_drives NOTIFY changed)
    Q_PROPERTY(bool loaded MEMBER m_loaded NOTIFY changed)
    // The disks could not be read here
    Q_PROPERTY(bool unreadable MEMBER m_unreadable NOTIFY changed)
    Q_PROPERTY(QVariantList languages READ languages CONSTANT)
    Q_PROPERTY(QString language READ language CONSTANT)
    Q_PROPERTY(bool largeText READ largeText CONSTANT)
    Q_PROPERTY(bool fromFlashDrive READ fromFlashDrive CONSTANT)
    Q_PROPERTY(bool batteryPowered READ batteryPowered CONSTANT)
    // assignment, downloading, checking, saved, writing, verifying, written, error
    Q_PROPERTY(QString status MEMBER m_status NOTIFY changed)
    // network, spot, write, stick-…, or what the helper refused
    Q_PROPERTY(QString error MEMBER m_error NOTIFY changed)

    // Name of the running system
    Q_PROPERTY(QString system MEMBER m_system NOTIFY changed)
    // This build knows where the system is published and whose signature to trust
    Q_PROPERTY(bool released READ released CONSTANT)
    // This build can write a flash drive
    Q_PROPERTY(bool writes READ writes CONSTANT)
    Q_PROPERTY(QVariantList sticks MEMBER m_sticks NOTIFY changed)
    // The system has no service for it
    Q_PROPERTY(bool sticksUnavailable MEMBER m_sticksUnavailable NOTIFY changed)
    Q_PROPERTY(QString file READ file NOTIFY changed)
    Q_PROPERTY(double done MEMBER m_done NOTIFY progressed)
    Q_PROPERTY(double total READ total NOTIFY changed)
public:
    explicit Launcher(QObject *parent = nullptr);
    ~Launcher() override { cancel(); }
    static QVariantList languages();
    static QString language();
    static bool largeText();
    static bool fromFlashDrive() { return false; }
    static bool batteryPowered() { return false; }
    static bool released();
    static bool writes();
    QString file() const { return m_offer[QStringLiteral("file")].toString(); }
    double total() const { return m_offer[QStringLiteral("size")].toDouble(); }
    Q_INVOKABLE static void changeLanguage(const QString &id);
    Q_INVOKABLE static void changeSize(bool larger, bool inWizard);
    Q_INVOKABLE static QString extent(double byte_count);
    Q_INVOKABLE void load();
    Q_INVOKABLE void download();
    // Stops and removes the unfinished file
    Q_INVOKABLE void cancel();
    Q_INVOKABLE void showFile();
    Q_INVOKABLE void loadSticks();
    Q_INVOKABLE void writeStick(const QString &id, const QString &fingerprint);
    // Back to the downloaded file; what is on the flash drive stays unfinished
    Q_INVOKABLE void stopWriting();
Q_SIGNALS:
    void changed();
    void progressed();
private:
    using Answer = std::function<void(const QVariantMap &)>;
    void helper(const QString &co, const QByteArray &input, Answer answer);
    void fetch(const QUrl &url, std::function<void(const QByteArray &)> answer);
    void offered(const QVariantMap &offer);
    void checkExisting();
    void receive();
    void finish();
    void fail(const QString &reason, bool keep = false);
    void setStatus(const QString &status);
    QString folder() const;
    QNetworkAccessManager m_network;
    static QString helperPath();
    QPointer<QNetworkReply> m_reply;
    QPointer<QProcess> m_writer;
    QVariantList m_sticks;
    bool m_sticksUnavailable = false, m_asking = false;
    // Grows with every start and cancel, a late answer of an old attempt is ignored
    int m_attempt = 0;
    QVariantList m_drives;
    QVariantMap m_offer;
    QFile m_part;
    QCryptographicHash m_hash{QCryptographicHash::Sha256};
    bool m_loaded = false, m_unreadable = false;
    QString m_status = QStringLiteral("assignment"), m_error, m_system;
    double m_done = 0;
};
