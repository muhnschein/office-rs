fn main() {
    println!("cargo:rustc-link-arg-bins=-Wl,--export-dynamic-symbol=main");
    #[cfg(feature = "sailfish")]
    sailfish();
}

#[cfg(feature = "sailfish")]
fn sailfish() {
    let env = |k: &str| {
        println!("cargo:rerun-if-env-changed={k}");
        std::env::var(k).unwrap_or_else(|_| panic!("set {k}"))
    };
    let qt = env("QT_INCLUDE_PATH");
    let mut b = cc::Build::new();
    b.cpp(true)
        .std("c++11")
        .warnings(false)
        .flag("-w")
        .file("cpp/app.cpp")
        .include("cpp")
        .include(&qt)
        .include(env("SAILFISHAPP_INCLUDE_PATH"));
    for m in ["QtCore", "QtGui", "QtQml", "QtQuick", "QtNetwork"] {
        b.include(format!("{qt}/{m}"));
    }
    if std::env::var_os("CARGO_FEATURE_BED").is_some() {
        b.file("bed/bed.cpp").include(format!("{qt}/QtGui"));
        println!("cargo:rerun-if-changed=bed");
        println!("cargo:rustc-link-arg-bins=-rdynamic");
    }
    b.define("QT_NO_VERSION_TAGGING", None)
        .define("HAVE_SAILFISHAPP", None)
        .compile("app");
    println!("cargo:rerun-if-changed=cpp");
    println!("cargo:rustc-link-search={}", env("QT_LIBRARY_PATH"));
    for l in ["Qt5Core", "Qt5Gui", "Qt5Qml", "Qt5Quick", "sailfishapp"] {
        println!("cargo:rustc-link-lib={l}");
    }
}
