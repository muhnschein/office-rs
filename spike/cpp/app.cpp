#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QGuiApplication>
#include <QImage>
#include <QMutex>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickImageProvider>
#include <QQuickView>
#include <QStandardPaths>
#include <sailfishapp.h>
#include <cstdio>

extern "C" {
void *spike_open(const char *path);
int spike_pages(const void *doc);
double spike_ratio(const void *doc, int page);
void spike_render(const void *doc, int page, unsigned width, unsigned char *out, size_t stride, unsigned height);
void spike_close(void *doc);
}

static QMutex docLock;
static void *doc = nullptr;

static QByteArray memory()
{
    QFile f("/proc/self/status");
    QByteArray out;
    if (f.open(QIODevice::ReadOnly)) {
        const QList<QByteArray> lines = f.readAll().split('\n');
        for (const QByteArray &line : lines)
            if (line.startsWith("VmHWM") || line.startsWith("VmRSS"))
                out += line.simplified() + ' ';
    }
    return out;
}

class Pages : public QQuickImageProvider
{
public:
    Pages() : QQuickImageProvider(QQuickImageProvider::Image, QQmlImageProviderBase::ForceAsynchronousImageLoading) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &requested) override
    {
        const int page = id.section('/', -1).toInt();
        QMutexLocker lock(&docLock);
        if (!doc)
            return QImage();
        const int w = requested.width() > 0 ? requested.width() : 1080;
        const int h = qRound(w * spike_ratio(doc, page));
        QElapsedTimer t;
        t.start();
        QImage img(w, h, QImage::Format_RGBA8888_Premultiplied);
        img.fill(Qt::white);
        spike_render(doc, page, w, img.bits(), img.bytesPerLine(), h);
        *size = img.size();
        fprintf(stderr, "officespike page %d %dx%d %lld ms %s\n", page, w, h, t.elapsed(), memory().constData());
        return img;
    }
};

class Engine : public QObject
{
    Q_OBJECT
public:
    Q_INVOKABLE int open(const QString &path)
    {
        QMutexLocker lock(&docLock);
        spike_close(doc);
        QElapsedTimer t;
        t.start();
        doc = spike_open(path.toUtf8().constData());
        const int pages = doc ? spike_pages(doc) : 0;
        fprintf(stderr, "officespike open %s %lld ms, %d pages %s\n", path.toUtf8().constData(), t.elapsed(), pages, memory().constData());
        return pages;
    }
    Q_INVOKABLE double ratio(int page) const { return doc ? spike_ratio(doc, page) : 1.0; }
    Q_INVOKABLE void painted(const QString &what) const { fprintf(stderr, "officespike painted %s\n", what.toUtf8().constData()); }
};

extern "C" int officespike_app(int argc, char **argv)
{
    QScopedPointer<QGuiApplication> app(SailfishApp::application(argc, argv));
    QScopedPointer<QQuickView> view(SailfishApp::createView());
    Engine engine;
    view->engine()->addImageProvider("page", new Pages);
    view->rootContext()->setContextProperty("engine", &engine);
    view->rootContext()->setContextProperty("samples", SailfishApp::pathTo("samples").toLocalFile());
    view->rootContext()->setContextProperty("startWith", QString::fromUtf8(qgetenv("OFFICESPIKE_DOC")));
    view->setSource(SailfishApp::pathTo("qml/main.qml"));
    view->show();
    return app->exec();
}

#include "app.moc"
