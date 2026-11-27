//! Caché propio del Launcher para sprites Pokémon #1..=#1025 (normales y shiny).
//! Usa WinHTTP nativo en C (`win_opt::http_get_bytes`) sin consolas ni dependencias externas.

use crate::saves::atomic_write_file;
use crate::win_opt;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

pub const MAX_DEX_ID: u16 = 1025;
const POKEAPI_HOST: &str = "raw.githubusercontent.com";

static IN_FLIGHT: OnceLock<Mutex<HashSet<(i32, bool)>>> = OnceLock::new();

#[derive(Debug, Clone, Default)]
pub struct SpritePackProgress {
    pub running: bool,
    pub total: usize,
    pub done: usize,
    pub errors: usize,
    pub finished_msg: Option<String>,
    pub cancel: Arc<AtomicBool>,
}

/// Directorio raíz propio del launcher (`sprites/pokemon` bajo `data_root`).
pub fn sprites_root_dir() -> PathBuf {
    crate::paths::AppPaths::get().sprites_dir()
}

/// Ruta local del sprite en la caché propia del launcher (si existe en disco).
pub fn local_sprite_path(species: i32, shiny: bool) -> Option<PathBuf> {
    if !(1..=MAX_DEX_ID as i32).contains(&species) {
        return None;
    }
    let root = sprites_root_dir();
    let p = if shiny {
        root.join("shiny").join(format!("{}.png", species))
    } else {
        root.join(format!("{}.png", species))
    };
    if p.is_file() {
        Some(p)
    } else if shiny {
        let norm = root.join(format!("{}.png", species));
        if norm.is_file() { Some(norm) } else { None }
    } else {
        None
    }
}

/// Cuenta cuántos sprites de la Pokédex Nacional (1..=1025) ya tiene guardados el launcher.
pub fn count_cached_base_sprites(root: &Path) -> usize {
    let mut n = 0usize;
    for id in 1..=MAX_DEX_ID {
        if root.join(format!("{}.png", id)).is_file() {
            n += 1;
        }
    }
    n
}

fn download_one_sprite(root: &Path, species: i32, shiny: bool) -> bool {
    let dst = if shiny {
        root.join("shiny").join(format!("{}.png", species))
    } else {
        root.join(format!("{}.png", species))
    };
    if dst.is_file() {
        return true;
    }
    let url_path = if shiny {
        format!("/PokeAPI/sprites/master/sprites/pokemon/shiny/{}.png", species)
    } else {
        format!("/PokeAPI/sprites/master/sprites/pokemon/{}.png", species)
    };
    let Ok(bytes) = win_opt::http_get_bytes(POKEAPI_HOST, 443, &url_path, 128 * 1024) else {
        return false;
    };
    // Validamos cabecera PNG (`89 50 4E 47`) antes de guardar atómicamente.
    if bytes.len() < 32 || !bytes.starts_with(b"\x89PNG") {
        return false;
    }
    atomic_write_file(&dst, &bytes).is_ok()
}

struct InFlightSpriteGuard(Vec<(i32, bool)>);
impl Drop for InFlightSpriteGuard {
    fn drop(&mut self) {
        if let Some(set) = IN_FLIGHT.get() {
            if let Ok(mut guard) = set.lock() {
                for key in &self.0 {
                    guard.remove(key);
                }
            }
        }
    }
}

/// Descarga en segundo plano (sin bloquear la UI) las especies faltantes del equipo actual.
pub fn ensure_party_sprites_async(party: &[(i32, bool)]) {
    let root = sprites_root_dir();
    let mut missing = Vec::new();
    let set = IN_FLIGHT.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut guard) = set.lock() {
        for &(species, shiny) in party {
            if !(1..=MAX_DEX_ID as i32).contains(&species) {
                continue;
            }
            if local_sprite_path(species, shiny).is_some() {
                continue;
            }
            if guard.insert((species, shiny)) {
                missing.push((species, shiny));
            }
        }
    }
    if missing.is_empty() {
        return;
    }
    thread::spawn(move || {
        let _guard = InFlightSpriteGuard(missing.clone());
        for &(species, shiny) in &missing {
            let _ = download_one_sprite(&root, species, shiny);
        }
    });
}

/// Descarga los 1,025 sprites Pokémon (#1..=#1025) a `sprites/pokemon/` usando 8 hilos paralelos.
pub fn start_bulk_download_1025(progress: Arc<Mutex<SpritePackProgress>>) {
    let stop = Arc::new(AtomicBool::new(false));
    {
        let Ok(mut p) = progress.lock() else {
            return;
        };
        if p.running {
            return;
        }
        *p = SpritePackProgress {
            running: true,
            total: MAX_DEX_ID as usize,
            done: 0,
            errors: 0,
            finished_msg: None,
            cancel: Arc::clone(&stop),
        };
    }

    thread::spawn(move || {
        let root = sprites_root_dir();
        let _ = fs::create_dir_all(&root);
        let next_id = Arc::new(AtomicUsize::new(1));
        let done = Arc::new(AtomicUsize::new(0));
        let errors = Arc::new(AtomicUsize::new(0));

        let mut workers = Vec::new();
        for _ in 0..8 {
            let next_id = Arc::clone(&next_id);
            let done = Arc::clone(&done);
            let errors = Arc::clone(&errors);
            let stop = Arc::clone(&stop);
            let progress = Arc::clone(&progress);
            let root = root.clone();
            workers.push(thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let id = next_id.fetch_add(1, Ordering::Relaxed);
                    if id > MAX_DEX_ID as usize {
                        break;
                    }
                    if !download_one_sprite(&root, id as i32, false) {
                        errors.fetch_add(1, Ordering::Relaxed);
                    }
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if d % 8 == 0 || d == MAX_DEX_ID as usize {
                        if let Ok(mut p) = progress.lock() {
                            p.done = d;
                            p.errors = errors.load(Ordering::Relaxed);
                        }
                    }
                }
            }));
        }

        for w in workers {
            let _ = w.join();
        }
        let d = done.load(Ordering::Relaxed);
        let e = errors.load(Ordering::Relaxed);
        let was_cancelled = stop.load(Ordering::Relaxed);
        if let Ok(mut p) = progress.lock() {
            p.running = false;
            p.done = d;
            p.errors = e;
            p.finished_msg = Some(if was_cancelled {
                format!("Descarga cancelada ({}/1025 sprites guardados).", d.saturating_sub(e))
            } else if e == 0 {
                format!("1025/1025 sprites Pokémon listos en {}.", root.display())
            } else {
                format!("Descargados {}/1025 sprites ({} pendientes por red).", d.saturating_sub(e), e)
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_cached_sprites_in_temp_dir_offline() {
        let base = std::env::temp_dir().join("reloaded_pkmn_sprites_count_test");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("1.png"), b"\x89PNGtest").unwrap();
        fs::write(base.join("25.png"), b"\x89PNGtest").unwrap();
        fs::write(base.join("1025.png"), b"\x89PNGtest").unwrap();
        assert_eq!(count_cached_base_sprites(&base), 3);
        let _ = fs::remove_dir_all(&base);
    }
}
