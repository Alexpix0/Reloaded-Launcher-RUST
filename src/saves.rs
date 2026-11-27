use reloaded_cleanroom::save::{self, Timestamp};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

#[derive(Debug, Clone)]
pub struct SaveFileInfo {
    pub slot: u16,
    pub path: PathBuf,
    pub file_size: u64,
    pub last_modified: Option<std::time::SystemTime>,
    pub digest_hex: String,
}

#[derive(Debug, Clone)]
pub struct BackupFileInfo {
    pub file_name: String,
    pub stem_key: String,
    pub inferred_slot: Option<u16>,
    pub path: PathBuf,
    pub file_size: u64,
    pub last_modified: Option<std::time::SystemTime>,
    pub digest_hex: String,
}

/// Escritura atómica segura (archivo temporal hermano + sync + rename)
pub fn atomic_write_file(target: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            fs::create_dir_all(parent)?;
        }
    }

    let ts = Timestamp::now().0;
    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("data.tmp");
    let tmp_path = target.with_file_name(format!(".{}.{}.tmp", file_name, ts));

    {
        let mut f = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }

    fs::rename(&tmp_path, target)?;
    Ok(())
}

pub struct SaveManager;

impl SaveManager {
    pub fn digest_hex(bytes: &[u8]) -> String {
        save::digest_bytes(bytes).to_string()
    }

    /// Lista los archivos de guardado (.sav / .savc / .savb) reales más recientes por cada ranura (1..=10)
    pub fn scan_saves(game_dir: &Path) -> Vec<SaveFileInfo> {
        let mut saves = Vec::new();
        let partidas_dir = game_dir.join("data").join("partidas");

        for slot in 1..=10 {
            let candidates = [
                game_dir.join(format!("Partida{}.sav", slot)),
                game_dir.join(format!("partida{}.sav", slot)),
                game_dir.join(format!("Save{}.sav", slot)),
                game_dir.join(format!("save{}.sav", slot)),
                partidas_dir.join(format!("reloaded{}.savc", slot)),
                partidas_dir.join(format!("reloaded{}.sav", slot)),
                partidas_dir.join(format!("reloaded{}.savb", slot)),
            ];

            let mut best: Option<(PathBuf, fs::Metadata, Option<std::time::SystemTime>)> = None;
            for path in candidates {
                if !path.is_file() {
                    continue;
                }
                let Ok(meta) = fs::metadata(&path) else {
                    continue;
                };
                let modified = meta.modified().ok();
                let replace = match &best {
                    None => true,
                    Some((_, _, best_mod)) => modified > *best_mod,
                };
                if replace {
                    best = Some((path, meta, modified));
                }
            }

            if let Some((path, metadata, last_modified)) = best {
                let bytes = fs::read(&path).unwrap_or_default();
                let digest_hex = Self::digest_hex(&bytes);
                saves.push(SaveFileInfo {
                    slot,
                    path,
                    file_size: metadata.len(),
                    last_modified,
                    digest_hex,
                });
            }
        }

        saves
    }

    /// Escanea los backups guardados en `/backups` ordenados del más reciente al más antiguo
    pub fn scan_backups(backups_dir: &Path) -> Vec<BackupFileInfo> {
        let mut list = Vec::new();
        let Ok(entries) = fs::read_dir(backups_dir) else {
            return list;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext_ok = path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("bak") || s.eq_ignore_ascii_case("sav"))
                .unwrap_or(false);
            if !ext_ok {
                continue;
            }

            let file_name = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let stem_key = file_name
                .split("_backup_")
                .next()
                .unwrap_or(&file_name)
                .to_string();
            let inferred_slot = stem_key
                .chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u16>()
                .ok();

            if let Ok(meta) = entry.metadata() {
                let bytes = fs::read(&path).unwrap_or_default();
                let digest_hex = Self::digest_hex(&bytes);
                list.push(BackupFileInfo {
                    file_name,
                    stem_key,
                    inferred_slot,
                    path,
                    file_size: meta.len(),
                    last_modified: meta.modified().ok(),
                    digest_hex,
                });
            }
        }

        list.sort_by(|a, b| b.last_modified.cmp(&a.last_modified));
        list
    }

    /// Crea un backup atómico con timestamp y snapshot para prevenir corrupción antes de iniciar
    pub fn create_automatic_backup(save_file: &Path, backups_dir: &Path) -> io::Result<PathBuf> {
        if !backups_dir.exists() {
            fs::create_dir_all(backups_dir)?;
        }

        let save_bytes = fs::read(save_file)?;
        if save_bytes.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "El archivo de partida está vacío (0 bytes); se aborta backup para no sobreescribir datos válidos",
            ));
        }

        let now = Timestamp::now().0;
        let file_stem = save_file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("partida");
        let backup_name = format!("{}_backup_{}.bak", file_stem, now);
        let backup_path = backups_dir.join(backup_name);

        atomic_write_file(&backup_path, &save_bytes)?;
        Ok(backup_path)
    }

    /// Realiza backups de todas las partidas detectadas antes de iniciar el juego
    pub fn backup_all_active_saves(game_dir: &Path, backups_dir: &Path) -> Vec<io::Result<PathBuf>> {
        let saves = Self::scan_saves(game_dir);
        let mut results = Vec::new();
        for s in saves {
            results.push(Self::create_automatic_backup(&s.path, backups_dir));
        }
        results
    }

    /// Restaura un backup de forma atómica creando antes un snapshot de seguridad de la partida actual
    pub fn restore_backup(
        backup_file: &Path,
        game_dir: &Path,
        target_slot: u16,
        backups_dir: &Path,
    ) -> io::Result<(PathBuf, Option<PathBuf>)> {
        let bytes = fs::read(backup_file)?;
        if bytes.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "El backup seleccionado está vacío (0 bytes).",
            ));
        }

        let target_path = game_dir.join(format!("Partida{}.sav", target_slot));
        let mut pre_snapshot = None;
        if target_path.is_file() {
            if let Ok(cur) = fs::read(&target_path) {
                if !cur.is_empty() {
                    pre_snapshot = Self::create_automatic_backup(&target_path, backups_dir).ok();
                }
            }
        }

        atomic_write_file(&target_path, &bytes)?;
        Ok((target_path, pre_snapshot))
    }

    /// Clona una ranura existente hacia otra ranura libre o elegida
    pub fn clone_save_slot(source_save: &Path, game_dir: &Path, target_slot: u16) -> io::Result<PathBuf> {
        let bytes = fs::read(source_save)?;
        if bytes.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "El archivo origen está vacío."));
        }
        let target = game_dir.join(format!("Partida{}.sav", target_slot));
        atomic_write_file(&target, &bytes)?;
        Ok(target)
    }

    /// Mueve una partida a la papelera segura `/backups/trash/` en lugar de borrarla definitivamente
    pub fn move_save_to_trash(save_file: &Path, backups_dir: &Path) -> io::Result<PathBuf> {
        let trash_dir = backups_dir.join("trash");
        fs::create_dir_all(&trash_dir)?;
        let stem = save_file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("partida");
        let dest = trash_dir.join(format!("{}_trash_{}.sav", stem, Timestamp::now().0));
        let bytes = fs::read(save_file)?;
        atomic_write_file(&dest, &bytes)?;
        fs::remove_file(save_file)?;
        Ok(dest)
    }

    /// Política de retención: conserva máximo `keep_per_stem` backups recientes no protegidos por ranura
    pub fn prune_old_backups(
        backups_dir: &Path,
        keep_per_stem: usize,
        pinned: &HashSet<String>,
    ) -> usize {
        if keep_per_stem == 0 {
            return 0;
        }
        let all = Self::scan_backups(backups_dir);
        let mut by_stem: BTreeMap<String, Vec<BackupFileInfo>> = BTreeMap::new();
        for b in all {
            by_stem.entry(b.stem_key.clone()).or_default().push(b);
        }

        let mut removed = 0;
        for (_stem, entries) in by_stem {
            let mut non_pinned_seen = 0usize;
            for b in entries {
                if pinned.contains(&b.file_name) {
                    continue;
                }
                non_pinned_seen += 1;
                if non_pinned_seen > keep_per_stem && fs::remove_file(&b.path).is_ok() {
                    removed += 1;
                }
            }
        }
        removed
    }

    /// Exporta todas las partidas activas y backups recientes en un paquete portátil `.zip`
    pub fn export_portable_saves_zip(
        game_dir: &Path,
        backups_dir: &Path,
        out_zip: &Path,
    ) -> io::Result<usize> {
        let saves = Self::scan_saves(game_dir);
        let file = fs::File::create(out_zip)?;
        let mut zip = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut count = 0usize;

        for s in saves {
            if let Ok(bytes) = fs::read(&s.path) {
                let name = format!("saves/Partida{}.sav", s.slot);
                zip.start_file(name, options)?;
                zip.write_all(&bytes)?;
                count += 1;
            }
        }

        for extra in ["launcher_config.json", "launcher_stats.json"] {
            let p = Path::new(extra);
            if p.is_file() {
                if let Ok(bytes) = fs::read(p) {
                    zip.start_file(extra, options)?;
                    zip.write_all(&bytes)?;
                    count += 1;
                }
            }
        }

        if backups_dir.is_dir() {
            for b in Self::scan_backups(backups_dir).into_iter().take(10) {
                if let Ok(bytes) = fs::read(&b.path) {
                    zip.start_file(format!("backups/{}", b.file_name), options)?;
                    zip.write_all(&bytes)?;
                    count += 1;
                }
            }
        }

        zip.finish()?;
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_backup_restore_and_retention() {
        let root = std::env::temp_dir().join(format!("reloaded_save_test_{}", Timestamp::now().0));
        let game = root.join("game");
        let backups = root.join("backups");
        fs::create_dir_all(&game).unwrap();

        let save1 = game.join("Partida1.sav");
        atomic_write_file(&save1, b"ORIGINAL_SAVE_V1").unwrap();
        let bk1 = SaveManager::create_automatic_backup(&save1, &backups).unwrap();
        assert!(bk1.is_file());

        // Sobreescribir partida y probar restauración con pre-restore snapshot
        atomic_write_file(&save1, b"NEW_PROGRESS_V2").unwrap();
        let (restored, pre_snap) = SaveManager::restore_backup(&bk1, &game, 1, &backups).unwrap();
        assert!(pre_snap.is_some());
        assert_eq!(fs::read(&restored).unwrap(), b"ORIGINAL_SAVE_V1");

        // Probar protección (pin) frente a poda
        let mut pinned = HashSet::new();
        let bk_name = bk1.file_name().unwrap().to_string_lossy().to_string();
        pinned.insert(bk_name.clone());
        let _ = SaveManager::prune_old_backups(&backups, 1, &pinned);
        assert!(bk1.exists());

        let _ = fs::remove_dir_all(&root);
    }
}

