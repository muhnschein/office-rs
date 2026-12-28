// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::qml_check::{qml_check_main, CHECK_FLAG};
use cpp::cpp;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};

cpp! {{
    #include <QtCore/QLocale>
    #include <QtCore/QTranslator>
    #include <QtGui/QGuiApplication>
    #include <QtQuick/QQuickView>
#ifdef OFFICE_SAILFISH
    #include <sailfishapp.h>

    static void officeInstallTranslation(QCoreApplication *app, const QString &directory)
    {
        const QString name = QStringLiteral("harbour-office-rs");
        QTranslator *english = new QTranslator(app);
        if (english->load(name, directory))
            app->installTranslator(english);
        QTranslator *local = new QTranslator(app);
        if (local->load(QLocale(), name, QStringLiteral("-"), directory))
            app->installTranslator(local);
    }

    static int officeShowApp(int argc, char **argv)
    {
        static int count = 0;
        count = argc;
        QScopedPointer<QGuiApplication> app(SailfishApp::application(count, argv));
        officeInstallTranslation(app.data(), SailfishApp::pathTo(QStringLiteral("translations")).toLocalFile());
        QScopedPointer<QQuickView> view(SailfishApp::createView());
        view->setSource(SailfishApp::pathToMainQml());
        view->show();
        return app->exec();
    }
#else
    static int officeShowApp(int, char **)
    {
        qWarning("built without the sailfish feature: only --qml-check works");
        return 2;
    }
#endif
}}

/// # Safety
/// `argc` and `argv` must be the arguments the C runtime passed to `main`.
pub unsafe fn run(argc: c_int, argv: *mut *mut c_char) -> c_int {
    crate::register_types();
    if argc > 1 && CStr::from_ptr(*argv.add(1)) == CHECK_FLAG {
        return qml_check_main(argc, argv);
    }
    cpp!([argc as "int", argv as "char**"] -> c_int as "int" { return officeShowApp(argc, argv); })
}
