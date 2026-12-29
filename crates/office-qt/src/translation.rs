// SPDX-License-Identifier: LGPL-2.1-or-later
use cpp::cpp;

cpp! {{
    #include <QtCore/QCoreApplication>
#ifdef OFFICE_SAILFISH
    #include <QtCore/QLocale>
    #include <QtCore/QTranslator>
    #include <QtCore/QUrl>
    #include <sailfishapp.h>

    static void officeInstallTranslation(QCoreApplication *app)
    {
        const QString directory = SailfishApp::pathTo(QStringLiteral("translations")).toLocalFile();
        const QString name = QStringLiteral("harbour-office-rs");
        QTranslator *english = new QTranslator(app);
        if (english->load(name, directory))
            app->installTranslator(english);
        QTranslator *local = new QTranslator(app);
        if (local->load(QLocale(), name, QStringLiteral("-"), directory))
            app->installTranslator(local);
    }
#else
    static void officeInstallTranslation(QCoreApplication *)
    {
    }
#endif
}}
