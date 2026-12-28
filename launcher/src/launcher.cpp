// SPDX-FileCopyrightText: 2026 Leven OS contributors
// SPDX-License-Identifier: GPL-3.0-or-later
#include "launcher.h"
#include <QCoreApplication>
#include <QDesktopServices>
#include <QDir>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QStandardPaths>
#include <QStorageInfo>
#include <QTimer>
#include <QWindow>
using namespace Qt::StringLiterals;

static const QUrl Offer(QStringLiteral(RELEASE_URL));

Launcher::Launcher(QObject *parent) : QObject(parent)
{
    // Limit of silence, not of the whole download
    m_network.setTransferTimeout(30'000);
    load();
}

bool Launcher::writes()
{
#ifdef WRITES_STICKS
    return true;
#else
    return false;
#endif
}

bool Launcher::released() { return Offer.isValid() && !Offer.isEmpty(); }

QVariantList Launcher::languages()
{
    return {QVariantMap{{u"id"_s, u"cs_CZ"_s}, {u"label"_s, u"Čeština"_s}}, QVariantMap{{u"id"_s, u"en_US"_s}, {u"label"_s, u"English"_s}}};
}

QString Launcher::language() { return QLocale().language() == QLocale::Czech ? u"cs_CZ"_s : u"en_US"_s; }
bool Launcher::largeText() { return qEnvironmentVariableIsSet("QT_SCALE_FACTOR"); }

// Texts and scale load at startup. The first process waits, it may be holding the unpacked program
static void startAgain(const QString &language)
{
    const auto windows = QGuiApplication::topLevelWindows();
    for (auto *w : windows)
        w->hide();
    auto *p = new QProcess(qApp);
    p->setProcessChannelMode(QProcess::ForwardedChannels);
    QObject::connect(p, &QProcess::finished, qApp, [](int code) { QCoreApplication::exit(code); });
    QObject::connect(p, &QProcess::errorOccurred, qApp, [windows](QProcess::ProcessError e) {
        if (e == QProcess::FailedToStart)
            for (auto *w : windows)
                w->show();
    });
    p->start(QCoreApplication::applicationFilePath(), {u"--language"_s, language});
}

void Launcher::changeLanguage(const QString &id) { startAgain(id); }

void Launcher::changeSize(bool larger, bool)
{
    if (larger)
        qputenv("QT_SCALE_FACTOR", "1.25");
    else
        qunsetenv("QT_SCALE_FACTOR");
    startAgain(language());
}

QString Launcher::extent(double b) { return QLocale().formattedDataSize(qint64(b), b >= 1e12 || (b >= 1e9 && b < 1e10) ? 1 : 0, QLocale::DataSizeSIFormat); }

void Launcher::setStatus(const QString &status)
{
    m_status = status;
    Q_EMIT changed();
}

// Tests substitute their own helper with invented disks
QString Launcher::helperPath()
{
    const QString test = qEnvironmentVariable("LEVEN_LAUNCHER_HELPER");
    return test.isEmpty() ? QCoreApplication::applicationDirPath() + u"/leven-launcher-helper"_s : test;
}

void Launcher::helper(const QString &co, const QByteArray &input, Answer answer)
{
    auto *p = new QProcess(this);
    const auto end = [p, answer] {
        p->deleteLater();
        answer(QJsonDocument::fromJson(p->readAllStandardOutput()).object().toVariantMap());
    };
    connect(p, &QProcess::finished, this, end);
    connect(p, &QProcess::errorOccurred, this, [end](QProcess::ProcessError e) { if (e == QProcess::FailedToStart) end(); });
    p->start(helperPath(), co.split(u' '));
    p->write(input);
    p->closeWriteChannel();
}

void Launcher::load()
{
    m_loaded = false;
    Q_EMIT changed();
    helper(u"check"_s, {}, [this](const QVariantMap &v) {
        m_drives = v[u"drives"_s].toList();
        m_system = v[u"system"_s].toString();
        m_unreadable = !v.contains(u"drives"_s);
        m_loaded = true;
        Q_EMIT changed();
    });
}

QString Launcher::folder() const { return QStandardPaths::writableLocation(QStandardPaths::DownloadLocation); }

void Launcher::fetch(const QUrl &url, std::function<void(const QByteArray &)> answer)
{
    m_reply = m_network.get(QNetworkRequest(url));
    connect(m_reply, &QNetworkReply::finished, this, [this, r = m_reply.data(), attempt = m_attempt, answer] {
        r->deleteLater();
        if (attempt != m_attempt)
            return;
        // Offers are short, anything longer is somebody else's page
        if (r->error() != QNetworkReply::NoError || r->size() > 65536)
            return fail(u"network"_s, true);
        answer(r->readAll());
    });
}

void Launcher::download()
{
    ++m_attempt;
    m_error.clear();
    setStatus(u"downloading"_s);
    // The rest of an interrupted file belongs to the offer that was already verified
    if (m_part.isOpen())
        return receive();
    m_offer.clear();
    m_done = 0;
    Q_EMIT changed();
    Q_EMIT progressed();
    fetch(Offer, [this](const QByteArray &offer) {
        QUrl signature = Offer;
        signature.setPath(Offer.path() + u".minisig"_s);
        fetch(signature, [this, offer](const QByteArray &signature) {
            const QJsonObject o{{u"offer"_s, QString::fromUtf8(offer)}, {u"signature"_s, QString::fromUtf8(signature)}};
            helper(u"release"_s, QJsonDocument(o).toJson(QJsonDocument::Compact), [this, attempt = m_attempt](const QVariantMap &v) {
                if (attempt == m_attempt)
                    offered(v);
            });
        });
    });
}

void Launcher::offered(const QVariantMap &offer)
{
    if (!offer[u"error"_s].toString().isEmpty() || offer[u"file"_s].toString().isEmpty())
        return fail(offer.value(u"error"_s, u"offer"_s).toString());
    m_offer = offer;
    Q_EMIT changed();
    if (QFile::exists(folder() + u'/' + file()))
        return checkExisting();
    // Half a gigabyte more, so that the running system does not choke
    if (QStorageInfo(folder()).bytesAvailable() < total() + 5e8)
        return fail(u"spot"_s);
    m_part.setFileName(folder() + u'/' + file() + u".part"_s);
    if (!m_part.open(QIODevice::WriteOnly | QIODevice::Truncate))
        return fail(u"write"_s);
    m_hash.reset();
    receive();
}

// The file is there from the last time: read it instead of downloading it again
void Launcher::checkExisting()
{
    setStatus(u"checking"_s);
    auto *f = new QFile(folder() + u'/' + file(), this);
    const auto wrong = [this, f] {
        f->deleteLater();
        fail(u"exists"_s);
    };
    if (!f->open(QIODevice::ReadOnly))
        return wrong();
    m_hash.reset();
    auto *t = new QTimer(f);
    connect(t, &QTimer::timeout, this, [this, f, wrong, attempt = m_attempt] {
        if (attempt != m_attempt)
            return f->deleteLater();
        const QByteArray b = f->read(8 << 20);
        m_hash.addData(b);
        m_done += b.size();
        Q_EMIT progressed();
        if (!b.isEmpty())
            return;
        if (m_hash.result().toHex() != m_offer[u"sha256"_s].toByteArray())
            return wrong();
        f->deleteLater();
        setStatus(u"saved"_s);
    });
    t->start(0);
}

void Launcher::receive()
{
    QString name = file();
    qint64 start = m_part.size(), end = qint64(total());
    if (const qint64 part = m_offer[u"part"_s].toLongLong(); part > 0) {
        const qint64 i = m_part.size() / part;
        name += u".%1"_s.arg(i + 1, 3, 10, u'0');
        start = m_part.size() % part;
        end = qMin(end, (i + 1) * part);
    }
    QNetworkRequest q(Offer.resolved(QUrl(name)));
    if (start > 0)
        q.setRawHeader("Range", "bytes=" + QByteArray::number(start) + '-');
    m_reply = m_network.get(q);
    // The disk may be slower than the network
    m_reply->setReadBufferSize(16 << 20);
    const auto take = [this, r = m_reply.data(), attempt = m_attempt, start, end] {
        if (attempt != m_attempt || m_status != "downloading"_L1)
            return;
        const int code = r->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        if (code != 200 && code != 206)
            return;
        // The server ignored where to continue and sends the beginning again
        if (code == 200 && !r->property("skip").isValid())
            r->setProperty("skip", start);
        QByteArray b = r->readAll();
        const qint64 skip = qMin(r->property("skip").toLongLong(), qint64(b.size()));
        if (skip > 0) {
            b.remove(0, skip);
            r->setProperty("skip", r->property("skip").toLongLong() - skip);
        }
        if (m_part.size() + b.size() > end)
            return fail(u"offer"_s);
        if (m_part.write(b) != b.size() || !m_part.flush())
            return fail(u"write"_s);
        m_hash.addData(b);
        m_done = m_part.size();
        Q_EMIT progressed();
    };
    connect(m_reply, &QNetworkReply::readyRead, this, take);
    connect(m_reply, &QNetworkReply::finished, this, [this, take, r = m_reply.data(), attempt = m_attempt, end] {
        r->deleteLater();
        take();
        if (attempt != m_attempt || m_status != "downloading"_L1)
            return;
        if (r->error() != QNetworkReply::NoError || m_part.size() < end)
            return fail(u"network"_s, true);
        if (m_part.size() < total())
            return receive();
        finish();
    });
}

void Launcher::finish()
{
    if (m_hash.result().toHex() != m_offer[u"sha256"_s].toByteArray())
        return fail(u"content"_s);
    m_part.close();
    if (!m_part.rename(folder() + u'/' + file()))
        return fail(u"write"_s);
    // Finished, a later failure must not remove it
    m_part.setFileName({});
    setStatus(u"saved"_s);
}

void Launcher::fail(const QString &reason, bool keep)
{
    ++m_attempt;
    if (m_reply)
        m_reply->abort();
    if (!keep && !m_part.fileName().isEmpty()) {
        m_part.close();
        m_part.remove();
    }
    m_error = reason;
    qWarning("launcher: %s", qPrintable(reason));
    setStatus(u"error"_s);
}

void Launcher::cancel()
{
    ++m_attempt;
    if (m_reply)
        m_reply->abort();
    if (m_writer)
        m_writer->kill();
    if (m_part.isOpen()) {
        m_part.close();
        m_part.remove();
    }
    m_error.clear();
    if (m_status != "assignment"_L1)
        setStatus(u"assignment"_s);
}

void Launcher::showFile() { QDesktopServices::openUrl(QUrl::fromLocalFile(folder())); }

void Launcher::loadSticks()
{
    // Asked again and again while the page is open
    if (m_asking)
        return;
    m_asking = true;
    helper(u"sticks %1"_s.arg(qint64(total())), {}, [this](const QVariantMap &v) {
        m_asking = false;
        const QVariantList found = v[u"sticks"_s].toList();
        const bool unavailable = !v.contains(u"sticks"_s);
        if (found == m_sticks && unavailable == m_sticksUnavailable)
            return;
        m_sticks = found;
        m_sticksUnavailable = unavailable;
        Q_EMIT changed();
    });
}

void Launcher::writeStick(const QString &id, const QString &fingerprint)
{
    if (!writes() || m_writer)
        return;
    m_error.clear();
    m_done = 0;
    Q_EMIT progressed();
    setStatus(u"writing"_s);
    auto *p = new QProcess(this);
    m_writer = p;
    connect(p, &QProcess::readyReadStandardOutput, this, [this, p] {
        while (p == m_writer && p->canReadLine()) {
            const QJsonObject v = QJsonDocument::fromJson(p->readLine()).object();
            const QString step = v[u"step"_s].toString();
            if (v.contains(u"error"_s))
                m_error = v[u"error"_s].toString();
            else if (step == "written"_L1)
                setStatus(u"written"_s);
            else if (const QString s = step == "verify"_L1 ? u"verifying"_s : u"writing"_s; s != m_status)
                setStatus(s);
            m_done = v[u"done"_s].toDouble(m_done);
            Q_EMIT progressed();
        }
    });
    const auto end = [this, p] {
        p->deleteLater();
        if (p != m_writer)
            return;
        m_writer = nullptr;
        if (m_status == "written"_L1)
            return;
        // The downloaded file is fine, so fail() must not touch it
        if (m_error.isEmpty())
            m_error = u"stick-write"_s;
        qWarning("launcher: %s", qPrintable(m_error));
        setStatus(u"error"_s);
    };
    connect(p, &QProcess::finished, this, end);
    connect(p, &QProcess::errorOccurred, this, [end](QProcess::ProcessError e) { if (e == QProcess::FailedToStart) end(); });
    p->start(helperPath(), {u"write"_s});
    const QJsonObject job{{u"id"_s, id}, {u"fingerprint"_s, fingerprint}, {u"image"_s, folder() + u'/' + file()}, {u"sha256"_s, m_offer[u"sha256"_s].toString()}, {u"size"_s, qint64(total())}};
    p->write(QJsonDocument(job).toJson(QJsonDocument::Compact));
    p->closeWriteChannel();
}

void Launcher::stopWriting()
{
    if (auto *p = m_writer.data()) {
        m_writer = nullptr;
        p->kill();
    }
    m_error.clear();
    setStatus(u"saved"_s);
}
