// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code)]
use crate::qml_check::{qml_check_main, CHECK_FLAG};
use crate::{heap, recent};
use cpp::cpp;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::time::Duration;

const FONTS: &str = "/usr/share/harbour-alcedo/fonts";
const LONGEST_GOODBYE: Duration = Duration::from_secs(5);
const LONGEST_WAIT: Duration = LONGEST_GOODBYE.saturating_add(Duration::from_secs(1));

cpp! {{
    #include <QtGui/QGuiApplication>
    #include <QtQuick/QQuickView>
#ifdef OFFICE_SAILFISH
    #include <sailfishapp.h>

    static void officeInstallTranslation(QCoreApplication *app);

    static int officeShowApp(int argc, char **argv)
    {
        static int count = 0;
        count = argc;
        QScopedPointer<QGuiApplication> app(SailfishApp::application(count, argv));
        officeInstallTranslation(app.data());
        QScopedPointer<QQuickView> view(SailfishApp::createView());
        view->setSource(SailfishApp::pathToMainQml());
        if (!app->arguments().contains(QStringLiteral("-prestart")))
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
/// `count` and `arguments` must be the arguments the C runtime passed to `main`.
#[allow(clippy::print_stderr)]
pub unsafe fn run(count: c_int, arguments: *mut *mut c_char) -> c_int {
    // SAFETY: the caller promises the arguments of `main`: `count` strings that live as long as the app.
    unsafe {
        crate::register_types();
        office_engine::add_fonts(Path::new(FONTS));
        if count > 1 && CStr::from_ptr(*arguments.add(1)) == CHECK_FLAG {
            return qml_check_main(count, arguments);
        }
        let _alone = recent::wait_for_the_app_before(LONGEST_WAIT);
        let ended = cpp!([count as "int", arguments as "char**"] -> c_int as "int" {
            return officeShowApp(count, arguments);
        });
        let nothing_more_comes = heap::exhausted().documents;
        if !nothing_more_comes && !office_engine::finish_owed_work(LONGEST_GOODBYE) {
            eprintln!("closed before everything was written");
        }
        ended
    }
}
