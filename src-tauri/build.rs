fn main() {
    tauri_build::build();

    // Bundle the mpv runtime next to the exe (dev runs load it at runtime).
    // Re-runs only when the dll itself changes.
    println!("cargo:rerun-if-changed=resources/libmpv-2.dll");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    // OUT_DIR = target/<profile>/build/kineto-<hash>/out  →  up 3 = profile dir
    if let Some(profile_dir) = out
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
    {
        let src = std::path::Path::new("resources/libmpv-2.dll");
        let dst = profile_dir.join("libmpv-2.dll");
        if src.exists() && !dst.exists() {
            let _ = std::fs::copy(src, dst);
        }
    }
}
