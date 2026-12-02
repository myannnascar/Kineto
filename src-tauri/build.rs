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
        // Refresh when the bundled dll changed — the old "only if missing" rule
        // silently kept a stale dll in target/ after a dll upgrade.
        let stale = match (std::fs::metadata(src), std::fs::metadata(&dst)) {
            (Ok(s), Ok(d)) => s.len() != d.len(),
            (Ok(_), Err(_)) => true,
            (Err(_), _) => false,
        };
        if stale {
            if std::fs::copy(src, &dst).is_ok() {
                if let (Ok(sm), Ok(f)) = (
                    std::fs::metadata(src),
                    std::fs::OpenOptions::new().write(true).open(&dst),
                ) {
                    if let Ok(t) = sm.modified() {
                        let _ = f.set_modified(t);
                    }
                }
            }
        }
    }
}
