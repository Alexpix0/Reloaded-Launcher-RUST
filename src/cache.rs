use crc32fast::Hasher;
use reloaded_cleanroom::save;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn default_schema_v1() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetCache {
    #[serde(default = "default_schema_v1")]
    pub schema_version: u32,
    pub last_zip_or_dir_hash: String,
    pub is_validated: bool,
    pub validation_timestamp: i64,
    pub asset_count: usize,
    #[serde(default)]
    pub bin_sha256: BTreeMap<String, String>,
}

impl Default for AssetCache {
    fn default() -> Self {
        Self {
            schema_version: default_schema_v1(),
            last_zip_or_dir_hash: String::new(),
            is_validated: false,
            validation_timestamp: 0,
            asset_count: 0,
            bin_sha256: BTreeMap::new(),
        }
    }
}

impl AssetCache {
    pub fn cache_path() -> PathBuf {
        crate::paths::AppPaths::get().cache_file()
    }

    pub fn load() -> Self {
        let path = Self::cache_path();
        if path.is_file() {
            if let Ok(data) = fs::read_to_string(&path) {
                if let Ok(mut cache) = serde_json::from_str::<Self>(&data) {
                    if cache.schema_version == 0 {
                        cache.schema_version = default_schema_v1();
                    }
                    return cache;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        crate::saves::atomic_write_file(&Self::cache_path(), json.as_bytes())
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

    /// Calcula y guarda SHA-256 offline de motores y DLLs ANGLE en `bin/` para verificación instantánea sin red.
    pub fn record_bin_hashes(&mut self, bin_dir: &Path) -> usize {
        let targets = [
            "gm8emulator.exe",
            "gm8emulator-online.exe",
            "libEGL.dll",
            "libGLESv2.dll",
            "d3dcompiler_47.dll",
            "libz.dll",
            "rosynch7.dll",
        ];
        let mut count = 0usize;
        for name in targets {
            let p = bin_dir.join(name);
            if let Ok(bytes) = fs::read(&p) {
                self.bin_sha256.insert(name.to_string(), save::digest_bytes(&bytes).to_string());
                count += 1;
            }
        }
        let _ = self.save();
        count
    }

    /// Valida de forma 100% offline que los binarios/DLLs presentes coincidan con los hashes registrados.
    pub fn verify_bin_hashes_offline(&self, bin_dir: &Path) -> (usize, usize) {
        let mut ok = 0usize;
        let mut total = 0usize;
        for (name, expected) in &self.bin_sha256 {
            total += 1;
            if let Ok(bytes) = fs::read(bin_dir.join(name)) {
                if save::digest_bytes(&bytes).to_string() == *expected {
                    ok += 1;
                }
            }
        }
        (ok, total)
    }
}
