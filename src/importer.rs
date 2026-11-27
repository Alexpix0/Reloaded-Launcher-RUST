use crate::cache::AssetCache;
use crate::saves::{rename_with_retry, unique_temp_path_for, TempFileGuard};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use zip::ZipArchive;

#[derive(Debug, Clone, Default)]
pub struct ImportProgress {
    pub total_files: usize,
    pub done_files: usize,
    pub current_file: String,
    pub finished: Option<Result<(usize, String), String>>,
    pub cancel: Arc<AtomicBool>,
}

/// Valida y resuelve una ruta relativa dentro de `base_canon` rechazando rutas absolutas, UNC y `..`.
pub fn safe_join_confined(base_canon: &Path, rel_name: &str) -> Result<PathBuf, String> {
    if rel_name.contains('\0') {
        return Err("Nombre de archivo inválido (NUL).".to_string());
    }
    let normalized = rel_name.replace('\\', "/");
    if normalized.starts_with('/') || normalized.starts_with("//") {
        return Err(format!("Ruta absoluta rechazada: {}", rel_name));
    }
    if normalized.as_bytes().get(1) == Some(&b':') {
        return Err(format!("Prefijo de unidad rechazado: {}", rel_name));
    }

    let mut clean_rel = PathBuf::new();
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(seg) => clean_rel.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Ruta fuera de directorio permitida rechazada: {}", rel_name));
            }
        }
    }
    if clean_rel.as_os_str().is_empty() {
        return Err("Entrada vacía en archivo comprimido.".to_string());
    }
    let joined = base_canon.join(&clean_rel);
    if !joined.starts_with(base_canon) {
        return Err(format!("Escape de directorio rechazado: {}", rel_name));
    }
    Ok(joined)
}

pub struct GameImporter;

impl GameImporter {
    /// Extrae de forma síncrona segura un archivo .zip de Pokémon Reloaded hacia la carpeta de destino
    #[allow(dead_code)]
    pub fn extract_game_zip(zip_path: &Path, target_dir: &Path, cache: &mut AssetCache) -> io::Result<usize> {
        let (count, hash) = Self::extract_zip_internal(zip_path, target_dir, None)?;
        if let Some(h) = hash {
            let _ = cache.mark_validated(h, count);
        }
        Ok(count)
    }

    /// Extrae un archivo `.zip` o `.7z` en un hilo separado reportando progreso para no congelar la UI
    pub fn start_async_zip_extract(archive_path: PathBuf, target_dir: PathBuf) -> Arc<Mutex<ImportProgress>> {
        let progress = Arc::new(Mutex::new(ImportProgress::default()));
        let progress_worker = Arc::clone(&progress);

        thread::spawn(move || {
            let is_7z = archive_path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("7z"))
                .unwrap_or(false);

            let result = if is_7z {
                Self::extract_7z_internal(&archive_path, &target_dir, Some(&progress_worker))
            } else {
                Self::extract_zip_internal(&archive_path, &target_dir, Some(&progress_worker))
            };

            if let Ok(mut guard) = progress_worker.lock() {
                match result {
                    Ok((count, hash_opt)) => {
                        guard.finished = Some(Ok((count, hash_opt.unwrap_or_default())));
                    }
                    Err(e) => {
                        guard.finished = Some(Err(e.to_string()));
                    }
                }
            }
        });

        progress
    }

    /// Extrae un pack de mod o shader (`.zip` o `.7z`) dentro de `game/mods/` de forma segura
    pub fn extract_mod_zip(archive_path: &Path, game_dir: &Path) -> io::Result<usize> {
        let mods_dir = if game_dir.is_file() {
            game_dir.parent().unwrap_or(Path::new("game")).join("mods")
        } else {
            game_dir.join("mods")
        };
        let is_7z = archive_path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("7z"))
            .unwrap_or(false);
        let (count, _) = if is_7z {
            Self::extract_7z_internal(archive_path, &mods_dir, None)?
        } else {
            Self::extract_zip_internal(archive_path, &mods_dir, None)?
        };
        Ok(count)
    }

    fn extract_7z_internal(
        archive_path: &Path,
        target_dir: &Path,
        progress: Option<&Arc<Mutex<ImportProgress>>>,
    ) -> io::Result<(usize, Option<String>)> {
        if !target_dir.exists() {
            fs::create_dir_all(target_dir)?;
        }
        let base_canon = fs::canonicalize(target_dir).unwrap_or_else(|_| target_dir.to_path_buf());
        let cancel_flag = progress
            .and_then(|p| p.lock().ok().map(|g| Arc::clone(&g.cancel)));

        let mut extracted_count = 0usize;
        sevenz_rust::decompress_file_with_extract_fn(archive_path, &base_canon, |entry, reader, _dest| {
            if cancel_flag.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Extracción cancelada por el usuario.").into());
            }
            let name = entry.name();
            let safe_dest = safe_join_confined(&base_canon, name)
                .map_err(|msg| io::Error::new(io::ErrorKind::InvalidData, msg))?;
            if !entry.is_directory() {
                extracted_count += 1;
                if let Some(p) = progress {
                    if let Ok(mut g) = p.lock() {
                        g.done_files = extracted_count;
                        g.current_file = name.to_string();
                    }
                }
            }
            sevenz_rust::default_entry_extract_fn(entry, reader, &safe_dest)
        })
        .map_err(|e| io::Error::new(io::ErrorKind::Other, format!("Error 7z: {}", e)))?;

        let hash = AssetCache::compute_file_crc32(archive_path).ok();
        Ok((extracted_count, hash))
    }

    fn extract_zip_internal(
        zip_path: &Path,
        target_dir: &Path,
        progress: Option<&Arc<Mutex<ImportProgress>>>,
    ) -> io::Result<(usize, Option<String>)> {
        if !target_dir.exists() {
            fs::create_dir_all(target_dir)?;
        }
        let base_canon = fs::canonicalize(target_dir).unwrap_or_else(|_| target_dir.to_path_buf());
        let cancel_flag = progress
            .and_then(|p| p.lock().ok().map(|g| Arc::clone(&g.cancel)));

        let file = File::open(zip_path)?;
        let mut archive = ZipArchive::new(file)?;
        let total = archive.len();
        if let Some(p) = progress {
            if let Ok(mut g) = p.lock() {
                g.total_files = total;
            }
        }

        let mut extracted_count = 0;

        for i in 0..total {
            if cancel_flag.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Extracción cancelada por el usuario."));
            }
            let mut entry = archive.by_index(i)?;
            let raw_name = entry.name().to_string();
            let outpath = match safe_join_confined(&base_canon, &raw_name) {
                Ok(p) => p,
                Err(_) => continue,
            };

            if let Some(p) = progress {
                if let Ok(mut g) = p.lock() {
                    g.done_files = i + 1;
                    g.current_file = raw_name.clone();
                }
            }

            if entry.is_dir() || raw_name.ends_with('/') || raw_name.ends_with('\\') {
                fs::create_dir_all(&outpath)?;
            } else {
                if let Some(parent) = outpath.parent() {
                    if !parent.exists() {
                        fs::create_dir_all(parent)?;
                    }
                }
                let tmp_out = unique_temp_path_for(&outpath);
                let mut guard = TempFileGuard::new(tmp_out.clone());
                {
                    let mut outfile = File::create(&tmp_out)?;
                    io::copy(&mut entry, &mut outfile)?;
                    outfile.sync_all()?;
                }
                rename_with_retry(&tmp_out, &outpath)?;
                guard.defuse();
                extracted_count += 1;
            }
        }

        let hash = AssetCache::compute_file_crc32(zip_path).ok();
        Ok((extracted_count, hash))
    }

    /// Calcula conteo y hash agregado rápido de los archivos clave en `/game`
    pub fn compute_dir_manifest_crc(game_dir: &Path) -> (usize, String) {
        if !game_dir.is_dir() {
            return (0, String::new());
        }
        let mut hasher = crc32fast::Hasher::new();
        let mut count = 0usize;
        let mut stack = vec![game_dir.to_path_buf()];

        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_dir() {
                    if p.file_name().and_then(|s| s.to_str()) != Some("mods") {
                        stack.push(p);
                    }
                } else if p.is_file() {
                    count += 1;
                    if let Ok(meta) = p.metadata() {
                        hasher.update(p.file_name().and_then(|s| s.to_str()).unwrap_or("").as_bytes());
                        hasher.update(&meta.len().to_le_bytes());
                    }
                }
            }
        }

        (count, format!("{:08x}", hasher.finalize()))
    }

    /// Valida si una carpeta contiene los componentes necesarios de Pokémon Reloaded
    pub fn check_game_folder(game_dir: &Path) -> (bool, Option<PathBuf>) {
        if !game_dir.is_dir() {
            return (false, None);
        }

        if let Ok(entries) = fs::read_dir(game_dir) {
            let mut best_exe: Option<(PathBuf, u64)> = None;

            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file()
                    && path
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.eq_ignore_ascii_case("exe"))
                        .unwrap_or(false)
                {
                    let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if file_name.to_lowercase().contains("reloaded") {
                        return (true, Some(path));
                    }
                    let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                    if size > 10 * 1024 * 1024 && best_exe.as_ref().map(|(_, s)| size > *s).unwrap_or(true) {
                        best_exe = Some((path, size));
                    }
                }
            }

            if let Some((path, _)) = best_exe {
                return (true, Some(path));
            }
        }

        (false, None)
    }

    /// Empaqueta un kit portátil `.zip` para el Jugador 2 (LAN / Hotspot sin internet):
    /// incluye el launcher, motores `bin/`, `reloaded-online.json` preconfigurado,
    /// `online.paquete`, `mundo.txt` y guía rápida `LEEME_LAN.txt`.
    pub fn export_portable_lan_bundle(
        dest_zip: &Path,
        config: &crate::config::LauncherConfig,
        bin_dir: &Path,
        host_ip_port: &str,
    ) -> Result<usize, String> {
        if let Some(parent) = dest_zip.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("No se pudo preparar directorio ZIP: {}", e))?;
            }
        }
        let tmp_zip = unique_temp_path_for(dest_zip);
        let mut guard = TempFileGuard::new(tmp_zip.clone());
        let file = File::create(&tmp_zip).map_err(|e| format!("No se pudo crear ZIP portátil: {}", e))?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut count = 0usize;

        fn push_bytes(
            zip: &mut zip::ZipWriter<File>,
            count: &mut usize,
            opts: zip::write::SimpleFileOptions,
            name: &str,
            bytes: &[u8],
        ) -> Result<(), String> {
            zip.start_file(name, opts)
                .map_err(|e| format!("ZIP start_file {}: {}", name, e))?;
            zip.write_all(bytes)
                .map_err(|e| format!("ZIP write {}: {}", name, e))?;
            *count += 1;
            Ok(())
        }

        fn push_file(
            zip: &mut zip::ZipWriter<File>,
            count: &mut usize,
            opts: zip::write::SimpleFileOptions,
            name: &str,
            path: &Path,
        ) -> Result<(), String> {
            let mut f = File::open(path).map_err(|e| format!("Abriendo {}: {}", path.display(), e))?;
            zip.start_file(name, opts)
                .map_err(|e| format!("ZIP start_file {}: {}", name, e))?;
            io::copy(&mut f, zip).map_err(|e| format!("ZIP copy {}: {}", name, e))?;
            *count += 1;
            Ok(())
        }

        if let Ok(exe) = std::env::current_exe() {
            if exe.is_file() {
                let _ = push_file(&mut zip, &mut count, opts, "Reloaded-Launcher.exe", &exe);
            }
        }

        if bin_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(bin_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                            let lower = name.to_ascii_lowercase();
                            if lower.ends_with(".exe") || lower.ends_with(".dll") {
                                push_file(&mut zip, &mut count, opts, &format!("bin/{}", name), &p)?;
                            }
                        }
                    }
                }
            }
        }

        let online_cfg = serde_json::json!({
            "enabled": true,
            "server": host_ip_port,
            "name": "Jugador2",
            "room": config.online.room,
            "password": "",
            "user_id": "",
            "session_token": ""
        });
        let json_bytes = serde_json::to_vec_pretty(&online_cfg).unwrap_or_default();
        push_bytes(&mut zip, &mut count, opts, "game/reloaded-online.json", &json_bytes)?;

        let game_dir = if config.game_path.is_file() {
            config.game_path.parent().unwrap_or_else(|| Path::new("."))
        } else {
            config.game_path.as_path()
        };
        for (zip_rel, rel_src) in [
            ("game/online.paquete", "online.paquete"),
            ("game/data/text/mundo.txt", "data/text/mundo.txt"),
            ("game/musica.sf2", "musica.sf2"),
        ] {
            let p = game_dir.join(rel_src);
            if p.is_file() {
                push_file(&mut zip, &mut count, opts, zip_rel, &p)?;
            }
        }

        let readme = format!(
            "KIT PORTATIL LAN - RELOADED LAUNCHER\r\n\
             ====================================\r\n\
             Host preconfigurado: {host_ip_port}\r\n\
             Sala LAN: {room}\r\n\r\n\
             Instrucciones para Jugador 2:\r\n\
             1. Copia el contenido de 'game/' dentro de la carpeta del juego de este PC (y 'bin/' junto a Reloaded-Launcher.exe).\r\n\
             2. Abre Reloaded-Launcher.exe -> pestana Online & LAN -> verifica 'Cliente LAN'.\r\n\
             3. Pulsa INICIAR POKEMON RELOADED.\r\n",
            host_ip_port = host_ip_port,
            room = config.online.room
        );
        push_bytes(&mut zip, &mut count, opts, "LEEME_LAN.txt", readme.as_bytes())?;

        let finished = zip.finish().map_err(|e| format!("Error finalizando ZIP portátil: {}", e))?;
        finished.sync_all().map_err(|e| format!("Error sincronizando ZIP portátil: {}", e))?;
        drop(finished);
        rename_with_retry(&tmp_zip, dest_zip).map_err(|e| format!("Error guardando ZIP portátil: {}", e))?;
        guard.defuse();
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_portable_lan_bundle_creates_valid_zip() {
        let base = std::env::temp_dir().join("reloaded_portable_lan_test");
        let _ = fs::remove_dir_all(&base);
        let game_dir = base.join("game");
        let bin_dir = base.join("bin");
        fs::create_dir_all(game_dir.join("data/text")).unwrap();
        fs::create_dir_all(&bin_dir).unwrap();
        fs::write(game_dir.join("online.paquete"), b"PKT").unwrap();
        fs::write(game_dir.join("data/text/mundo.txt"), b"mundo=1").unwrap();
        fs::write(bin_dir.join("gm8emulator-online.exe"), b"MZ").unwrap();

        let mut cfg = crate::config::LauncherConfig::default();
        cfg.game_path = game_dir.clone();
        cfg.online.room = "SalaCoop".to_string();

        let zip_path = base.join("kit.zip");
        let packed = GameImporter::export_portable_lan_bundle(&zip_path, &cfg, &bin_dir, "192.168.1.44:7777").unwrap();
        assert!(packed >= 4);

        let f = File::open(&zip_path).unwrap();
        let mut ar = ZipArchive::new(f).unwrap();
        let mut names = Vec::new();
        for i in 0..ar.len() {
            names.push(ar.by_index(i).unwrap().name().to_string());
        }
        assert!(names.iter().any(|n| n == "game/reloaded-online.json"));
        assert!(names.iter().any(|n| n == "game/online.paquete"));
        assert!(names.iter().any(|n| n == "bin/gm8emulator-online.exe"));
        assert!(names.iter().any(|n| n == "LEEME_LAN.txt"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn path_confinement_blocks_traversal_and_absolute_paths() {
        let base = std::env::temp_dir().join(format!("reloaded_imp_confine_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        assert!(safe_join_confined(&base, "..\\evil.exe").is_err());
        assert!(safe_join_confined(&base, "sub/../../evil.exe").is_err());
        assert!(safe_join_confined(&base, "C:\\Windows\\system32\\cmd.exe").is_err());
        assert!(safe_join_confined(&base, "D:drive_rel.txt").is_err());
        assert!(safe_join_confined(&base, "/abs/path").is_err());
        assert!(safe_join_confined(&base, "ok\0nul.txt").is_err());

        let ok = safe_join_confined(&base, "data/text/mundo.txt").unwrap();
        assert!(ok.ends_with("mundo.txt"));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn extract_zip_aborts_cleanly_when_cancelled() {
        use std::io::Write;
        let base = std::env::temp_dir().join(format!("reloaded_imp_cancel_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let zip_path = base.join("pkg.zip");
        let dest_dir = base.join("out");
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            for i in 0..5 {
                zw.start_file(format!("file_{}.txt", i), opts).unwrap();
                zw.write_all(b"payload").unwrap();
            }
            zw.finish().unwrap();
        }
        let progress = Arc::new(Mutex::new(ImportProgress {
            total_files: 5,
            cancel: Arc::new(AtomicBool::new(true)),
            ..Default::default()
        }));
        let res = GameImporter::extract_zip_internal(&zip_path, &dest_dir, Some(&progress));
        assert!(res.is_err());
        assert_eq!(res.unwrap_err().kind(), io::ErrorKind::Interrupted);

        let _ = fs::remove_dir_all(&base);
    }
}
