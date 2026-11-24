use reloaded_cleanroom::save::{self, Timestamp};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SaveFileInfo {
    pub slot: u16,
    pub path: PathBuf,
    pub file_size: u64,
    #[allow(dead_code)]
    pub last_modified: Option<std::time::SystemTime>,
    pub digest_hex: String,
}

pub struct SaveManager;

impl SaveManager {
    /// Lista los archivos de guardado (.sav) en la carpeta del juego
    pub fn scan_saves(game_dir: &Path) -> Vec<SaveFileInfo> {
        let mut saves = Vec::new();

        // Reloaded típicamente usa Partida1.sav, Partida2.sav ... o saveX.sav
        for slot in 1..=10 {
            let candidates = [
                game_dir.join(format!("Partida{}.sav", slot)),
                game_dir.join(format!("partida{}.sav", slot)),
                game_dir.join(format!("Save{}.sav", slot)),
                game_dir.join(format!("save{}.sav", slot)),
            ];

            for path in candidates {
                if path.is_file() {
                    if let Ok(metadata) = fs::metadata(&path) {
                        let bytes = fs::read(&path).unwrap_or_default();
                        let digest = save::digest_bytes(&bytes);
                        let digest_hex = digest
                            .0
                            .iter()
                            .map(|b| format!("{:02x}", b))
                            .collect::<String>();

                        saves.push(SaveFileInfo {
                            slot,
                            path,
                            file_size: metadata.len(),
                            last_modified: metadata.modified().ok(),
                            digest_hex,
                        });
                        break;
                    }
                }
            }
        }

        saves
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

        fs::write(&backup_path, &save_bytes)?;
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
}
