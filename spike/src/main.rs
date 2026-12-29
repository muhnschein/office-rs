#![cfg_attr(feature = "sailfish", no_main)]

#[cfg(feature = "deck")]
mod deck;
mod doc;
#[cfg(feature = "sailfish")]
mod ffi;
#[cfg(feature = "grid")]
mod grid;
#[cfg(feature = "word")]
mod word;

use doc::Doc;
use serde_json::json;
use std::path::Path;
use std::time::Instant;

fn ms(t: Instant) -> f64 {
    (t.elapsed().as_secs_f64() * 1e4).round() / 10.0
}

fn status_mib(key: &str) -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix(key))
        .and_then(|v| v.trim_start_matches(':').split_whitespace().next()?.parse::<f64>().ok())
        .map_or(0.0, |kb| (kb / 102.4).round() / 10.0)
}

fn write_png(path: &Path, r: &doc::Raster) -> Result<(), String> {
    image::save_buffer(path, &r.rgba, r.width, r.height, image::ColorType::Rgba8).map_err(|e| e.to_string())
}

fn edits(d: &mut Doc, width: u32, mut edit: impl FnMut(&mut Doc, usize) -> Result<(), String>) -> serde_json::Value {
    let one = |i| {
        let t = Instant::now();
        edit(d, i)?;
        let changed = ms(t);
        drop(d.render(0, width));
        Ok::<_, String>([changed, ms(t)])
    };
    match (0..5).map(one).collect::<Result<Vec<_>, _>>() {
        Ok(v) => json!(v),
        Err(e) => json!(e),
    }
}

fn bench(file: &Path, width: u32, pages: usize, out: Option<&Path>) -> Result<serde_json::Value, String> {
    let rss0 = status_mib("VmRSS");
    let t = Instant::now();
    #[allow(unused_mut)]
    let mut d = Doc::open(file)?;
    let open = ms(t);
    let rss_open = status_mib("VmRSS");
    let n = d.page_count();
    let mut cold = Vec::new();
    let mut warm = Vec::new();
    let mut size = (0, 0);
    for i in 0..n.min(pages) {
        let t = Instant::now();
        let r = d.render(i, width);
        cold.push(ms(t));
        size = (r.width, r.height);
        if let Some(dir) = out {
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            write_png(&dir.join(format!("{stem}-{:03}.png", i + 1)), &r)?;
        }
        let t = Instant::now();
        drop(d.render(i, width));
        warm.push(ms(t));
    }
    let peak_view = status_mib("VmHWM");
    let drawn = edits(&mut d, width, |d, i| match d {
        #[cfg(feature = "word")]
        Doc::Word(w) => w.type_character().map(drop),
        #[cfg(feature = "grid")]
        Doc::Grid(g) => g.set_cell(i),
        #[cfg(feature = "deck")]
        Doc::Deck(k) if i == 0 => k.start_typing(),
        #[cfg(feature = "deck")]
        Doc::Deck(k) => k.type_character(),
    });
    let mut extra = json!({ "edit_ms_then_with_redraw_ms": drawn });
    match &mut d {
        #[cfg(feature = "word")]
        Doc::Word(w) => {
            extra["parse_ms"] = json!(w.parse_ms.round());
            extra["layout_ms"] = json!(w.layout_ms.round());
            let mut keys = Vec::new();
            for _ in 0..5 {
                match w.type_character() {
                    Ok((e, l)) => keys.push(json!([(e * 10.0).round() / 10.0, (l * 10.0).round() / 10.0])),
                    Err(e) => extra["type_error"] = json!(e),
                }
            }
            extra["type_edit_layout_ms"] = json!(keys);
            let t = Instant::now();
            extra["save_bytes"] = json!(w.save().map(|b| b.len()));
            extra["save_ms"] = json!(ms(t));
        }
        #[cfg(feature = "grid")]
        Doc::Grid(g) => {
            extra["parse_ms"] = json!(g.parse_ms.round());
            let t = Instant::now();
            extra["save_bytes"] = json!(g.save().map(|b| b.len()));
            extra["save_ms"] = json!(ms(t));
        }
        #[cfg(feature = "deck")]
        Doc::Deck(k) => {
            extra["parse_ms"] = json!(k.parse_ms.round());
            extra["lost"] = json!(k.lost);
            let t = Instant::now();
            extra["save_bytes"] = json!(k.save().map(|b| b.len()));
            extra["save_ms"] = json!(ms(t));
        }
    }
    Ok(json!({
        "file": file.file_name().map(|s| s.to_string_lossy()), "open_ms": open, "pages": n, "px": [size.0, size.1],
        "render_cold_ms": cold, "render_warm_ms": warm,
        "rss_start_mib": rss0, "rss_open_mib": rss_open, "peak_view_mib": peak_view, "peak_mib": status_mib("VmHWM"),
        "extra": extra,
    }))
}

#[cfg(not(feature = "sailfish"))]
fn main() {
    bench_main();
}

#[cfg(feature = "sailfish")]
#[repr(align(128))]
struct HybrisTlsGap(#[allow(dead_code)] u8);

#[cfg(feature = "sailfish")]
thread_local! {
    static HYBRIS_TLS_GAP: HybrisTlsGap = const { HybrisTlsGap(0) };
}

#[cfg(feature = "sailfish")]
unsafe extern "C" {
    fn officespike_app(argc: i32, argv: *mut *mut std::ffi::c_char) -> i32;
}

/// # Safety
/// Called by the C runtime with the process arguments.
#[cfg(feature = "sailfish")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: i32, argv: *mut *mut std::ffi::c_char) -> i32 {
    HYBRIS_TLS_GAP.with(|g| {
        std::hint::black_box(g as *const HybrisTlsGap);
    });
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        bench_main();
        return 0;
    }
    unsafe { officespike_app(argc, argv) }
}

fn bench_main() {
    let a: Vec<String> = std::env::args().skip(1).filter(|a| a != "--bench").collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let Some(file) = a.first() else {
        eprintln!("usage: FILE [--width PX] [--pages N] [--out DIR]");
        std::process::exit(2);
    };
    let width = get("--width").and_then(|v| v.parse().ok()).unwrap_or(1080);
    let pages = get("--pages").and_then(|v| v.parse().ok()).unwrap_or(5);
    let out = get("--out");
    match bench(Path::new(file), width, pages, out.as_deref().map(Path::new)) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            println!("{}", json!({"file": file, "error": e}));
            std::process::exit(1);
        }
    }
}
