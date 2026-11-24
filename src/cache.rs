use crc32fast::Hasher;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetCache {
    pub last_zip_or_dir_hash: String,
    pub is_validated: bool,
    pub validation_timestamp: i64,
    pub asset_count: usize,
}

impl Default for AssetCache {
    fn default() -> Self {
        Self {
            last_zip_or_dir_hash: String::new(),
            is_validated: false,
            validation_timestamp: 0,
            asset_count: 0,
        }
    }
}

impl AssetCache {
    const CACHE_FILE: &'static str = "launcher_cache.json";

    pub fn load() -> Self {
        if Path::new(Self::CACHE_FILE).exists() {
            if let Ok(data) = fs::read_to_string(Self::CACHE_FILE) {
                if let Ok(cache) = serde_json::from_str(&data) {
                    return cache;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        fs::write(Self::CACHE_FILE, json)
    }

    /// Calcula un hash rápido CRC32 sobre un archivo ZIP o el contenido de la carpeta del juego
    pub fn compute_file_crc32(path: &Path) -> io::Result<String> {
        let mut file = File::open(path)?;
        let mut hasher = Hasher::new();
        let mut buffer = [0u8; 64 * 1024];

        loop {
            let bytes_read = file.read(&mut buffer)?;
            if bytes_read == 0 {
                break;
            }
            hasher.update(&buffer[..bytes_read]);
        }

        Ok(format!("{:08x}", hasher.finalize()))
    }

    /// Comprueba si se puede omitir el escaneo de assets (-S) porque ya fueron validados
    #[allow(dead_code)]
    pub fn can_skip_asset_scan(&self, current_hash: &str) -> bool {
        self.is_validated && !self.last_zip_or_dir_hash.is_empty() && self.last_zip_or_dir_hash == current_hash
    }

    /// Marca los assets como validados y guarda el nuevo hash
    pub fn mark_validated(&mut self, current_hash: String, count: usize) -> io::Result<()> {
        self.last_zip_or_dir_hash = current_hash;
        self.is_validated = true;
        self.asset_count = count;
        self.validation_timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        self.save()
    }
}
