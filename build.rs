fn main() {
    let target = std::env::var("TARGET").expect("TARGET doit être défini par Cargo");
    if target.contains("windows") {
        let out_dir = std::path::PathBuf::from(
            std::env::var_os("OUT_DIR").expect("OUT_DIR doit être défini par Cargo"),
        );
        let icon_path = out_dir.join("cleanox.ico");
        std::fs::write(&icon_path, create_icon()).expect("impossible de générer l'icône CleaNox");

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

fn create_icon() -> Vec<u8> {
    const SIZE: usize = 32;
    const PIXEL_BYTES: usize = SIZE * SIZE * 4;
    const MASK_BYTES: usize = SIZE * 4;
    let mut image = Vec::with_capacity(40 + PIXEL_BYTES + MASK_BYTES);

    image.extend_from_slice(&40_u32.to_le_bytes());
    image.extend_from_slice(&(SIZE as i32).to_le_bytes());
    image.extend_from_slice(&((SIZE * 2) as i32).to_le_bytes());
    image.extend_from_slice(&1_u16.to_le_bytes());
    image.extend_from_slice(&32_u16.to_le_bytes());
    image.extend_from_slice(&0_u32.to_le_bytes());
    image.extend_from_slice(&((PIXEL_BYTES + MASK_BYTES) as u32).to_le_bytes());
    image.extend_from_slice(&0_i32.to_le_bytes());
    image.extend_from_slice(&0_i32.to_le_bytes());
    image.extend_from_slice(&0_u32.to_le_bytes());
    image.extend_from_slice(&0_u32.to_le_bytes());

    for y in (0..SIZE).rev() {
        for x in 0..SIZE {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(6.0, 26.0);
            let cy = py.clamp(6.0, 26.0);
            let on_tile = (px - cx).powi(2) + (py - cy).powi(2) <= 36.0;
            let distance = ((px - 14.0).powi(2) + (py - 14.0).powi(2)).sqrt();
            let on_ring = (5.3..=7.3).contains(&distance) && px < 20.0;
            let on_handle = (19..=25).contains(&x)
                && (19..=25).contains(&y)
                && (y as isize - x as isize).abs() <= 1;

            let (blue, green, red, alpha) = if on_ring || on_handle {
                (191, 212, 45, 255)
            } else if on_tile {
                (57, 35, 24, 255)
            } else {
                (0, 0, 0, 0)
            };
            image.extend_from_slice(&[blue, green, red, alpha]);
        }
    }

    image.resize(image.len() + MASK_BYTES, 0);

    let mut icon = Vec::with_capacity(22 + image.len());
    icon.extend_from_slice(&0_u16.to_le_bytes());
    icon.extend_from_slice(&1_u16.to_le_bytes());
    icon.extend_from_slice(&1_u16.to_le_bytes());
    icon.extend_from_slice(&[SIZE as u8, SIZE as u8, 0, 0]);
    icon.extend_from_slice(&1_u16.to_le_bytes());
    icon.extend_from_slice(&32_u16.to_le_bytes());
    icon.extend_from_slice(&(image.len() as u32).to_le_bytes());
    icon.extend_from_slice(&22_u32.to_le_bytes());
    icon.extend_from_slice(&image);
    icon
}
