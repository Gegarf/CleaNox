fn main() {
    let target = std::env::var("TARGET").expect("TARGET doit être défini par Cargo");
    if target.contains("windows") {
        println!("cargo:rerun-if-changed=icon.ico");
        let out_dir = std::path::PathBuf::from(
            std::env::var_os("OUT_DIR").expect("OUT_DIR doit être défini par Cargo"),
        );
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
            .expect("CARGO_MANIFEST_DIR doit être défini par Cargo");
        let icon_path = std::path::Path::new(&manifest_dir).join("icon.ico");

        let mut resource = winres::WindowsResource::new();
        resource.set_icon(icon_path.to_str().expect("chemin d'icône non valide"));
        resource.set("ProductName", "CleaNox");
        resource.set("FileDescription", "CleaNox");
        if target.ends_with("-windows-gnu") {
            let windres = std::env::var("WINDRES").unwrap_or_else(|_| {
                format!(
                    "{}-w64-mingw32-windres",
                    target.split('-').next().expect("cible Cargo invalide")
                )
            });
            resource.set_windres_path(&windres);
        }
        resource
            .compile()
            .expect("impossible d'intégrer l'icône CleaNox à l'exécutable");
        if target.ends_with("-windows-gnu") {
            println!(
                "cargo:rustc-link-arg-bins={}",
                out_dir.join("resource.o").display()
            );
        }
    }
}
