#include <QClipboard>
#include <QElapsedTimer>
#include <QFile>
#include <QGuiApplication>
#include <QImage>
#include <QInputMethodEvent>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPointer>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickView>
#include <QQuickWindow>
#include <QRunnable>
#include <QSGSimpleTextureNode>
#include <QThreadPool>
#include <QTimer>
#ifdef HAVE_SAILFISHAPP
#include <sailfishapp.h>
#endif
#include <cstdio>

extern "C" {
void *trial_open(const char *path, float width, void (*notify)(void *), void *ctx);
char *trial_adopt(void *t);
quint64 trial_ime(void *t, const char *preedit, const char *commit, int from, int len, int place);
quint64 trial_key(void *t, bool enter);
quint64 trial_typed(void *t, const char *text);
void trial_close(void *t);
quint64 trial_touch(void *t, int kind, float x, float y);
quint64 trial_run(void *t, const char *id, const char *params);
char *trial_surrounding(void *t, int *cursor, int *anchor);
char *trial_selected(void *t);
char *trial_point(const char *input, int caret, int last, const char *name);
void trial_give_back(char *s);
const void *trial_view(void *t);
void trial_view_drop(const void *v);
void trial_tile(const void *v, double x, double y, unsigned w, unsigned h, double scale, unsigned char *out);
}

static QElapsedTimer clock_;

static QString take(char *s)
{
    const QString out = QString::fromUtf8(s);
    trial_give_back(s);
    return out;
}

static void say(const QString &line)
{
    fprintf(stderr, "edittrial %lld %s\n", clock_.elapsed(), line.toUtf8().constData());
}

class Paper;

class Draw : public QObject, public QRunnable
{
    Q_OBJECT
public:
    Draw(const void *view, quint64 revision, QPoint tile, QSize size, double scale)
        : m_view(view), m_revision(revision), m_tile(tile), m_size(size), m_scale(scale) {}
    void run() override
    {
        QElapsedTimer t;
        t.start();
        QImage img(m_size, QImage::Format_RGBA8888_Premultiplied);
        trial_tile(m_view, double(m_tile.x()) * m_size.width(), double(m_tile.y()) * m_size.height(), m_size.width(), m_size.height(), m_scale, img.bits());
        trial_view_drop(m_view);
        emit done(img, m_revision, m_tile, m_scale, int(t.elapsed()));
    }
signals:
    void done(const QImage &img, quint64 revision, const QPoint &tile, double scale, int ms);
private:
    const void *m_view;
    quint64 m_revision;
    QPoint m_tile;
    QSize m_size;
    double m_scale;
};

struct Tile {
    QImage image;
    QSGTexture *texture = nullptr;
    quint64 revision = 0;
    bool drawing = false;
    bool fresh = false;
};

static bool operator<(const QPoint &a, const QPoint &b)
{
    return a.y() != b.y() ? a.y() < b.y() : a.x() < b.x();
}

class Paper : public QQuickItem
{
    Q_OBJECT
    Q_PROPERTY(QVariantMap state READ state NOTIFY stateChanged)
    Q_PROPERTY(double scaling MEMBER m_scale NOTIFY scalingChanged)
    Q_PROPERTY(QRectF seen READ seen WRITE setSeen NOTIFY seenChanged)
    Q_PROPERTY(double cut MEMBER m_cut NOTIFY gapChanged)
    Q_PROPERTY(double gap MEMBER m_gap NOTIFY gapChanged)
    Q_PROPERTY(bool typing MEMBER m_typing WRITE setTyping NOTIFY typingChanged)
public:
    Paper()
    {
        setFlag(ItemHasContents);
        connect(this, &Paper::gapChanged, this, &QQuickItem::update);
        connect(this, &QQuickItem::windowChanged, this, [this](QQuickWindow *w) {
            if (w)
                connect(w, &QQuickWindow::frameSwapped, this, &Paper::shown, Qt::QueuedConnection);
        });
        m_pool.setMaxThreadCount(3);
    }
    ~Paper()
    {
        if (m_trial)
            trial_close(m_trial);
        m_pool.waitForDone();
    }

    QVariantMap state() const { return m_state; }
    QRectF seen() const { return m_seen; }
    void setTyping(bool on)
    {
        if (on == m_typing)
            return;
        m_typing = on;
        setFlag(ItemAcceptsInputMethod, on);
        emit typingChanged();
    }
    void setSeen(const QRectF &r)
    {
        if (r == m_seen)
            return;
        m_seen = r;
        emit seenChanged();
        ask();
    }

    Q_INVOKABLE bool open(const QString &path, double width)
    {
        QElapsedTimer t;
        t.start();
        m_trial = trial_open(path.toUtf8().constData(), float(width), &Paper::notify, this);
        say(QString("open %1 %2 ms").arg(path).arg(t.elapsed()));
        return m_trial;
    }
    Q_INVOKABLE double touch(int kind, double x, double y) { return m_trial ? trial_touch(m_trial, kind, float(x), float(y)) : 0; }
    Q_INVOKABLE double run(const QString &id, const QString &params) { return !m_trial ? 0 : trial_run(m_trial, id.toUtf8().constData(), params.toUtf8().constData()); }
    Q_INVOKABLE QString selected() const { return m_trial ? take(trial_selected(m_trial)) : QString(); }
    Q_INVOKABLE QVariantMap point(const QString &input, int caret, int last, const QString &name) const
    {
        return parse(take(trial_point(input.toUtf8().constData(), caret, last, name.toUtf8().constData())));
    }
    Q_INVOKABLE double toPage(double y) const { return y < m_cut ? y : y + m_gap; }
    Q_INVOKABLE double toDocument(double y) const { return y < m_cut ? y : qMax(m_cut, y - m_gap); }
    Q_INVOKABLE void say(const QString &line) const { ::say(line); }
    Q_INVOKABLE void send(const QString &preedit, const QString &commit, int from, int len) { input(preedit, commit, from, len, -1); }

    QVariant inputMethodQuery(Qt::InputMethodQuery query) const override
    {
        int cursor = 0, anchor = 0;
        QString text;
        if (m_trial)
            text = take(trial_surrounding(m_trial, &cursor, &anchor));
        switch (query) {
        case Qt::ImEnabled: return m_typing;
        case Qt::ImSurroundingText: return text;
        case Qt::ImCursorPosition: return cursor;
        case Qt::ImAnchorPosition: return anchor;
        case Qt::ImCurrentSelection: return m_trial ? take(trial_selected(m_trial)) : QString();
        case Qt::ImHints: return int(Qt::ImhMultiLine);
        case Qt::ImCursorRectangle: {
            const QVariantMap c = m_state.value("caret").toMap();
            const double y = c.value("y").toDouble() * m_scale;
            return QRectF(c.value("x").toDouble() * m_scale, y < m_cut ? y : y + m_gap, 2, c.value("h").toDouble() * m_scale);
        }
        default: return QQuickItem::inputMethodQuery(query);
        }
    }

signals:
    void stateChanged();
    void scalingChanged();
    void seenChanged();
    void gapChanged();
    void typingChanged();
    void typed();

protected:
    void inputMethodEvent(QInputMethodEvent *e) override
    {
        int place = -1;
        for (const QInputMethodEvent::Attribute &a : e->attributes())
            if (a.type == QInputMethodEvent::Selection)
                place = a.start;
        if (m_trial)
            input(e->preeditString(), e->commitString(), e->replacementStart(), e->replacementLength(), place);
        e->accept();
    }
    void keyPressEvent(QKeyEvent *e) override
    {
        if (!m_trial)
            return e->ignore();
        if (e->key() == Qt::Key_Backspace || e->key() == Qt::Key_Return || e->key() == Qt::Key_Enter)
            after(trial_key(m_trial, e->key() != Qt::Key_Backspace), e->key() == Qt::Key_Backspace ? "backspace" : "enter");
        else if (!e->text().isEmpty() && e->text().at(0).isPrint())
            after(trial_typed(m_trial, e->text().toUtf8().constData()), "typed " + e->text());
        else
            return e->ignore();
        e->accept();
    }
    void geometryChanged(const QRectF &now, const QRectF &before) override
    {
        QQuickItem::geometryChanged(now, before);
        update();
    }
    QSGNode *updatePaintNode(QSGNode *root, UpdatePaintNodeData *) override
    {
        if (!root)
            root = new QSGNode;
        while (QSGNode *n = root->firstChild()) {
            root->removeChildNode(n);
            delete n;
        }
        qDeleteAll(m_dead);
        m_dead.clear();
        for (auto it = m_tiles.begin(); it != m_tiles.end(); ++it) {
            Tile &t = it.value();
            if (t.fresh) {
                delete t.texture;
                t.texture = window()->createTextureFromImage(t.image, QQuickWindow::TextureIsOpaque);
                t.fresh = false;
                t.image = QImage();
                if (m_answered && t.revision >= m_answeredBy && it.key().y() == m_waitRow)
                    m_uploaded = true;
            }
            if (!t.texture)
                continue;
            const double top = it.key().y() * tileHeight, left = it.key().x() * tileWidth;
            const double above = qBound(0.0, m_cut - top, double(tileHeight));
            if (m_gap <= 0 || above >= tileHeight)
                piece(root, t.texture, QRectF(left, top, tileWidth, tileHeight), 0);
            else if (above <= 0)
                piece(root, t.texture, QRectF(left, top + m_gap, tileWidth, tileHeight), 0);
            else {
                piece(root, t.texture, QRectF(left, top, tileWidth, above), 0);
                piece(root, t.texture, QRectF(left, top + above + m_gap, tileWidth, tileHeight - above), above);
            }
        }
        return root;
    }

private slots:
    void adopt()
    {
        const QVariantMap s = parse(take(trial_adopt(m_trial)));
        if (s.isEmpty())
            return;
        m_state = s;
        m_revision += 1;
        if (s.value("interrupted").toBool()) {
            ::say("interrupted: the keyboard's word does not fit the text any more");
            QGuiApplication::inputMethod()->reset();
        }
        if (m_waitFor > 0 && s.value("seq").toULongLong() >= m_waitFor && !m_answered) {
            m_answered = true;
            m_answeredBy = m_revision;
            m_answer = m_since.elapsed();
            m_waitRow = int(s.value("caret").toMap().value("y").toDouble() * m_scale / tileHeight);
        }
        emit stateChanged();
        ask();
        if (hasActiveFocus() && m_typing)
            updateInputMethod(Qt::ImQueryInput);
        const QString note = s.value("note").toString();
        if (!note.isEmpty())
            ::say("note " + note);
    }
    void drawn(const QImage &img, quint64 revision, const QPoint &at, double scale, int ms)
    {
        if (!m_tiles.contains(at))
            return;
        Tile &t = m_tiles[at];
        t.drawing = false;
        if (scale == m_scale && revision >= t.revision) {
            t.image = img;
            t.fresh = true;
            t.revision = revision;
            m_drawMs = ms;
            update();
        }
        ask();
    }
    void shown()
    {
        if (!m_uploaded)
            return;
        m_uploaded = false;
        ::say(QString("key %1 seq %2 engine %3 ms tile %4 ms on screen %5 ms (edit %6 layout %7 ops %8)")
              .arg(m_what).arg(m_waitFor).arg(m_answer).arg(m_drawMs).arg(m_since.elapsed())
              .arg(m_state.value("editMs").toDouble(), 0, 'f', 1).arg(m_state.value("layoutMs").toDouble(), 0, 'f', 1).arg(m_state.value("ops").toInt()));
        m_waitFor = 0;
        m_answered = false;
    }

private:
    static void notify(void *self) { QMetaObject::invokeMethod(static_cast<Paper *>(self), "adopt", Qt::QueuedConnection); }
    static QVariantMap parse(const QString &s) { return QJsonDocument::fromJson(s.toUtf8()).object().toVariantMap(); }

    void piece(QSGNode *root, QSGTexture *texture, const QRectF &where, double from)
    {
        auto *n = new QSGSimpleTextureNode;
        n->setTexture(texture);
        n->setRect(where);
        n->setSourceRect(QRectF(0, from, where.width(), where.height()));
        root->appendChildNode(n);
    }
    void input(const QString &preedit, const QString &commit, int from, int len, int place)
    {
        after(trial_ime(m_trial, preedit.toUtf8().constData(), commit.toUtf8().constData(), from, len, place),
              QString("[%1][%2] %3 %4 %5").arg(preedit, commit).arg(from).arg(len).arg(place));
    }
    void after(quint64 seq, const QString &what)
    {
        if (seq != m_sent) {
            m_sent = seq;
            if (m_waitFor == 0 || m_since.elapsed() > 5000) {
                m_waitFor = seq;
                m_what = what;
                m_answered = false;
                m_waitRow = -1;
                m_since.start();
            } else {
                ::say("key " + what + " while waiting");
            }
        }
        updateInputMethod(Qt::ImQueryInput);
        emit typed();
    }
    void ask()
    {
        if (!m_trial || m_scale <= 0 || m_state.isEmpty())
            return;
        const double w = m_state.value("w").toDouble() * m_scale, h = m_state.value("h").toDouble() * m_scale;
        const double top = toDocument(m_seen.top()), bottom = toDocument(m_seen.bottom());
        const int c0 = qMax(0, int(m_seen.left() / tileWidth)), c1 = qMin(int((w - 1) / tileWidth), int(m_seen.right() / tileWidth));
        const int r0 = qMax(0, int(top / tileHeight) - 1), r1 = qMin(int((h - 1) / tileHeight), int(bottom / tileHeight) + 1);
        QList<QPoint> wanted;
        for (int r = r0; r <= r1; ++r)
            for (int c = c0; c <= c1; ++c)
                wanted << QPoint(c, r);
        bool lost = false;
        for (auto it = m_tiles.begin(); it != m_tiles.end();) {
            const bool far = it.key().y() < r0 - 2 || it.key().y() > r1 + 2 || it.key().y() * tileHeight >= h || it.key().x() < c0 - 1 || it.key().x() > c1 + 1;
            if (far && !it.value().drawing) {
                if (it.value().texture)
                    m_dead << it.value().texture;
                it = m_tiles.erase(it);
                lost = true;
            } else {
                ++it;
            }
        }
        if (lost)
            update();
        const int caret = int(m_state.value("caret").toMap().value("y").toDouble() * m_scale / tileHeight);
        for (const QPoint &p : wanted) {
            Tile &t = m_tiles[p];
            if (t.drawing || t.revision == m_revision)
                continue;
            const void *view = trial_view(m_trial);
            if (!view)
                return;
            t.drawing = true;
            auto *job = new Draw(view, m_revision, p, QSize(tileWidth, tileHeight), m_scale);
            connect(job, &Draw::done, this, &Paper::drawn, Qt::QueuedConnection);
            m_pool.start(job, p.y() == caret ? 2 : 1);
        }
    }

    static const int tileWidth = 1080;
    static const int tileHeight = 512;
    void *m_trial = nullptr;
    QVariantMap m_state;
    QMap<QPoint, Tile> m_tiles;
    QList<QSGTexture *> m_dead;
    QThreadPool m_pool;
    QRectF m_seen;
    double m_scale = 1, m_cut = 0, m_gap = 0;
    bool m_typing = false;
    quint64 m_revision = 0, m_sent = 0, m_waitFor = 0, m_answeredBy = 0;
    int m_waitRow = -1, m_drawMs = 0;
    qint64 m_answer = 0;
    bool m_answered = false, m_uploaded = false;
    QElapsedTimer m_since;
    QString m_what;
};

extern "C" void edittrial_register()
{
    clock_.start();
    qmlRegisterType<Paper>("Trial", 1, 0, "Paper");
}

#ifdef HAVE_SAILFISHAPP
extern "C" int edittrial_app(int argc, char **argv)
{
    QScopedPointer<QGuiApplication> app(SailfishApp::application(argc, argv));
    edittrial_register();
    QScopedPointer<QQuickView> view(SailfishApp::createView());
    view->rootContext()->setContextProperty("samples", SailfishApp::pathTo("samples").toLocalFile());
    view->rootContext()->setContextProperty("startWith", QString::fromUtf8(qgetenv("EDITTRIAL_DOC")));
    view->setSource(SailfishApp::pathTo("qml/main.qml"));
    view->show();
    return app->exec();
}
#endif

#include "app.moc"
