#![cfg_attr(feature = "sailfish", no_main)]

mod desk;
#[cfg(feature = "sailfish")]
mod ffi;
mod formula;
mod grid;
mod shadow;
mod sheet;
#[cfg(test)]
mod tests;
mod word;

#[cfg(not(feature = "sailfish"))]
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    bench(&a[0], a.get(1).is_none_or(|m| m == "web"));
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
    #[cfg(feature = "bed")]
    fn edittrial_bed(argc: i32, argv: *mut *mut std::ffi::c_char) -> i32;
    #[cfg(not(feature = "bed"))]
    fn edittrial_app(argc: i32, argv: *mut *mut std::ffi::c_char) -> i32;
}

/// # Safety
/// Called by the C runtime with the process arguments.
#[cfg(feature = "sailfish")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: i32, argv: *mut *mut std::ffi::c_char) -> i32 {
    HYBRIS_TLS_GAP.with(|g| {
        std::hint::black_box(g as *const HybrisTlsGap);
    });
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("--bench") {
        bench(&a[1], a.get(2).is_none_or(|m| m == "web"));
        return 0;
    }
    #[cfg(feature = "bed")]
    return unsafe { edittrial_bed(argc, argv) };
    #[cfg(not(feature = "bed"))]
    unsafe {
        edittrial_app(argc, argv)
    }
}

fn bench(path: &str, web: bool) {
    let ms = |t: std::time::Instant| t.elapsed().as_secs_f64() * 1e3;
    let t = std::time::Instant::now();
    let mut w = word::Word::open(path, 250.0, web).expect("opens");
    let v = w.view();
    println!(
        "open {:.0} ms, {} pages, {}x{}",
        ms(t),
        v.json["pages"],
        v.json["w"],
        v.json["h"]
    );
    let h = v.json["h"].as_f64().unwrap_or(1.0);
    let scale = 1080.0 / v.json["w"].as_f64().unwrap_or(250.0);
    for at in [0.0, 0.5, 0.95] {
        w.apply(word::Op::Touch(word::Touch::Caret {
            x: 100.0,
            y: (h * at) as f32,
        }));
        drop(w.view());
        let mut out = String::new();
        for c in "hello wo".chars() {
            let t = std::time::Instant::now();
            w.apply(word::Op::Edit(shadow::Edit::Replace {
                back: 0,
                fwd: 0,
                text: c.into(),
                preedit: 0,
            }));
            let e = ms(t);
            let v = w.view();
            let l = ms(t) - e;
            let y = v.json["caret"]["y"].as_f64().unwrap_or(0.0) * scale;
            let t = std::time::Instant::now();
            let px = v.tile(0.0, (y / 512.0).floor() * 512.0, 1080, 512, scale);
            out += &format!("  {e:.1}+{l:.1}+{:.1}", ms(t));
            assert_eq!(px.len(), 1080 * 512 * 4);
        }
        println!("at {at}: edit+layout+tile{out}");
    }
}
