// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::qml_check::{qml_check_main, CHECK_FLAG};
use crate::{heap, recent};
use cpp::cpp;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::time::Duration;

const FONTS: &str = "/usr/share/harbour-kirjo/fonts";
const LONGEST_GOODBYE: Duration = Duration::from_secs(5);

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
/// `argc` and `argv` must be the arguments the C runtime passed to `main`.
pub unsafe fn run(argc: c_int, argv: *mut *mut c_char) -> c_int {
    unsafe {
        crate::register_types();
        office_engine::add_fonts(Path::new(FONTS));
        if argc > 1 && CStr::from_ptr(*argv.add(1)) == CHECK_FLAG {
            return qml_check_main(argc, argv);
        }
        let _alone = recent::wait_for_the_app_before(LONGEST_GOODBYE + LONGEST_GOODBYE / 5);
        let ended =
            cpp!([argc as "int", argv as "char**"] -> c_int as "int" { return officeShowApp(argc, argv); });
        let nothing_more_comes = heap::exhausted().documents;
        if !nothing_more_comes && !office_engine::finish_owed_work(LONGEST_GOODBYE) {
            eprintln!("closed before everything was written");
        }
        ended
    }
}
