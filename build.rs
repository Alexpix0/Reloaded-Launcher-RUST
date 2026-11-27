use std::env;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

#[path = "src/app_icon.rs"]
mod app_icon;

fn encode_ico(sizes: &[u32]) -> Vec<u8> {
    let count = sizes.len() as u16;
    let mut images: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());

    for &size in sizes {
        let rgba = app_icon::generate_rgba(size);
        let and_row_bytes = ((size + 31) / 32) * 4;
        let and_size = and_row_bytes * size;
        let dib_size = 40 + (size * size * 4) + and_size;

        let mut dib = Vec::with_capacity(dib_size as usize);
        // BITMAPINFOHEADER (40 bytes)
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(size as i32).to_le_bytes());
        dib.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // altura * 2 por máscara AND
        dib.extend_from_slice(&1u16.to_le_bytes()); // planes
        dib.extend_from_slice(&32u16.to_le_bytes()); // 32bpp BGRA
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&(size * size * 4).to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0i32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());

        // Pixeles BGRA en orden bottom-up
        for y in (0..size).rev() {
            for x in 0..size {
                let i = ((y * size + x) * 4) as usize;
                dib.push(rgba[i + 2]); // B
                dib.push(rgba[i + 1]); // G
                dib.push(rgba[i]);     // R
                dib.push(rgba[i + 3]); // A
            }
        }
        // Máscara AND (ceros; la transparencia real usa el canal alfa de 32bpp)
        dib.resize(dib.len() + and_size as usize, 0);
        images.push((size, dib));
    }

    let mut ico = Vec::new();
    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (sizes.len() as u32) * 16;
    for (size, dib) in &images {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        ico.push(dim);
        ico.push(dim);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(dib.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += dib.len() as u32;
    }

    for (_, dib) in images {
        ico.extend_from_slice(&dib);
    }

    ico
}

fn main() {
    println!("cargo:rerun-if-changed=src/app_icon.rs");
    println!("cargo:rerun-if-changed=native/win_opt.c");
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    cc::Build::new()
        .file("native/win_opt.c")
        .warnings(false)
        .compile("reloaded_win_opt");
    println!("cargo:rustc-link-lib=advapi32");
    println!("cargo:rustc-link-lib=winhttp");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let ico_path = out_dir.join("launcher.ico");
    let rc_path = out_dir.join("icon.rc");
    let res_path = out_dir.join("icon.res");

    let ico_bytes = encode_ico(&[16, 32, 48, 256]);
    let mut f = File::create(&ico_path).expect("failed to create launcher.ico");
    f.write_all(&ico_bytes).expect("failed to write launcher.ico");

    let mut rc = File::create(&rc_path).expect("failed to create icon.rc");
    writeln!(rc, "1 ICON \"launcher.ico\"").expect("failed to write icon.rc");

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "gnu" {
        // Ejecutar windres dentro de OUT_DIR con rutas relativas evita fallos por espacios en Windows
        let status = Command::new("windres")
            .current_dir(&out_dir)
            .args(["-O", "coff", "-i", "icon.rc", "-o", "icon.res"])
            .status()
            .expect("No se pudo ejecutar windres.exe (w64devkit)");
        assert!(status.success(), "windres falló compilando icon.rc");
        println!("cargo:rustc-link-arg-bin=reloaded-launcher={}", res_path.display());
    }
}
