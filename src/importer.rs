use crate::cache::AssetCache;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

pub struct GameImporter;

impl GameImporter {
    /// Extrae de forma segura un archivo .zip de Pokémon Reloaded hacia la carpeta de destino
    pub fn extract_game_zip(zip_path: &Path, target_dir: &Path, cache: &mut AssetCache) -> io::Result<usize> {
        if !target_dir.exists() {
            fs::create_dir_all(target_dir)?;
        }

        let file = File::open(zip_path)?;
        let mut archive = ZipArchive::new(file)?;
        let mut extracted_count = 0;

        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let enclosed_name = match file.enclosed_name() {
                Some(path) => path.to_owned(),
                None => continue, // Evita path traversal vulnerabilities (Zip Slip)
            };

            let outpath = target_dir.join(enclosed_name);

            if file.name().ends_with('/') {
                fs::create_dir_all(&outpath)?;
            } else {
                if let Some(p) = outpath.parent() {
                    if !p.exists() {
                        fs::create_dir_all(p)?;
                    }
                }
                let mut outfile = File::create(&outpath)?;
                io::copy(&mut file, &mut outfile)?;
                extracted_count += 1;
            }
        }

        // Calcular hash del zip original para la caché
        if let Ok(hash) = AssetCache::compute_file_crc32(zip_path) {
            let _ = cache.mark_validated(hash, extracted_count);
        }

        Ok(extracted_count)
    }

    /// Valida si una carpeta contiene los componentes necesarios de Pokémon Reloaded
    pub fn check_game_folder(game_dir: &Path) -> (bool, Option<PathBuf>) {
        if !game_dir.is_dir() {
            return (false, None);
        }

        let candidates = [
            game_dir.join("Pokemon Reloaded.exe"),
            game_dir.join("Pokemon Reloaded"),
            game_dir.join("game.exe"),
        ];

        for c in candidates {
            if c.is_file() {
                return (true, Some(c));
            }
        }

        (false, None)
    }
}
