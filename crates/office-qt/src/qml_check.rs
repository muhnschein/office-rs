// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code)]
use crate::c_string;
use cpp::cpp;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};

pub const CHECK_FLAG: &CStr = c"--qml-check";

cpp! {{
    #include <QtCore/QCoreApplication>
    #include <QtCore/QElapsedTimer>
    #include <QtCore/QEventLoop>
    #include <QtCore/QFileInfo>
    #include <QtCore/QLibraryInfo>
    #include <QtCore/QStringList>
    #include <QtCore/QUrl>
    #include <QtGui/QGuiApplication>
    #include <QtQml/QQmlComponent>
    #include <QtQml/QQmlEngine>
    #include <cstdio>
    #include <memory>

    static void officeInstallTranslation(QCoreApplication *app);
    static QStringList *officeProblems = nullptr;
    static QString officeFolder;

    static qint64 officeHangSeconds()
    {
        bool given = false;
        const int seconds = qEnvironmentVariableIntValue("OFFICE_QML_CHECK_SECONDS", &given);
        return given ? seconds : 20;
    }

    static void officeNote(bool problem, const QString &where, const QString &text)
    {
        static const QString qt = QLibraryInfo::location(QLibraryInfo::Qml2ImportsPath) + QLatin1Char('/');
        const bool ours = (!where.isEmpty() && !where.contains(qt)) || text.contains(officeFolder);
        if (officeProblems && problem && ours)
            *officeProblems << text;
        else
            std::fprintf(stderr, "note    %s\n", qPrintable(text));
    }

    static void officeCheckMessage(QtMsgType type, const QMessageLogContext &context, const QString &text)
    {
        const QString where = QString::fromUtf8(context.file ? context.file : "");
        officeNote(type != QtDebugMsg && type != QtInfoMsg, where, where + QStringLiteral(": ") + text);
    }

    static QStringList officeCheckFile(const QString &file)
    {
        QStringList problems;
        officeProblems = &problems;
        officeFolder = QFileInfo(file).absolutePath() + QLatin1Char('/');
        {
            QQmlEngine engine;
            engine.setOutputWarningsToStandardError(false);
            QObject::connect(&engine, &QQmlEngine::warnings, [](const QList<QQmlError> &errors) {
                for (const QQmlError &error : errors)
                    officeNote(true, error.url().toString(), error.toString());
            });
            QQmlComponent component(&engine, QUrl::fromLocalFile(file), QQmlComponent::PreferSynchronous);
            while (component.isLoading())
                QCoreApplication::processEvents();
            std::unique_ptr<QObject> object(component.isReady() ? component.create() : nullptr);
            const bool isTest = QFileInfo(file).fileName().startsWith(QLatin1String("tst_"));
            for (int spin = 0; spin < 10; ++spin)
                QCoreApplication::processEvents();
            QElapsedTimer hang;
            hang.start();
            while (object && isTest && !object->property("reachedEnd").toBool() && problems.isEmpty()
                   && hang.elapsed() < officeHangSeconds() * 1000)
                QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
            for (const QQmlError &error : component.errors())
                problems << error.toString();
            if (!object && problems.isEmpty())
                problems << QStringLiteral("could not be created");
            if (object && isTest && !object->property("reachedEnd").toBool())
                problems << QStringLiteral("checks unproven: root reachedEnd is not true");
        }
        officeProblems = nullptr;
        return problems;
    }

    static int officeQmlCheck(int argc, char **argv)
    {
        static int count = 0;
        count = argc;
        QGuiApplication app(count, argv);
        officeInstallTranslation(&app);
        const QStringList files = QCoreApplication::arguments().mid(2);
        const QtMessageHandler previous = qInstallMessageHandler(officeCheckMessage);
        int failures = 0;
        for (const QString &file : files) {
            const QStringList problems = officeCheckFile(file);
            for (const QString &problem : problems)
                std::printf("ERROR   %s\n", qPrintable(problem));
            std::printf("%s %s\n", problems.isEmpty() ? "ok     " : "FAILED ", qPrintable(file));
            failures += problems.isEmpty() ? 0 : 1;
        }
        qInstallMessageHandler(previous);
        std::printf("%d of %d files failed\n", failures, static_cast<int>(files.size()));
        return failures || files.isEmpty() ? 1 : 0;
    }
}}

pub(crate) unsafe fn qml_check_main(count: c_int, arguments: *mut *mut c_char) -> c_int {
    // SAFETY: the caller promises `count` arguments that outlive the call.
    cpp!(unsafe [count as "int", arguments as "char**"] -> c_int as "int" {
        return officeQmlCheck(count, arguments);
    })
}

#[must_use]
pub fn qml_check(files: &[&str]) -> c_int {
    crate::register_types();
    let owned: Vec<_> = std::iter::once(c"harbour-alcedo".to_owned())
        .chain(std::iter::once(CHECK_FLAG.to_owned()))
        .chain(files.iter().map(|file| c_string(file)))
        .collect();
    let mut arguments: Vec<*mut c_char> = owned.iter().map(|text| text.as_ptr().cast_mut()).collect();
    let count = c_int::try_from(arguments.len()).unwrap_or(c_int::MAX);
    arguments.push(std::ptr::null_mut());
    // SAFETY: `arguments` ends with null and points into `owned`, and both outlive the call.
    unsafe { qml_check_main(count, arguments.as_mut_ptr()) }
}
