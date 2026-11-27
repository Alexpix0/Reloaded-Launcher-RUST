//! Lector de Ficha de Entrenador viva: detecta ranura real, metadata `.nfo`,
//! `launcher_card.json` exportado por OpenGMK y decodifica los `.gif`/`.png` de `/game/data/`.

use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct PartyMonInfo {
    pub species: i32,
    pub level: i32,
    #[serde(default)]
    pub shiny: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
struct LauncherCardJson {
    #[serde(default)]
    slot: u16,
    #[serde(default)]
    trainer_name: String,
    #[serde(default)]
    prota_index: i32,
    #[serde(default)]
    prota_vestuario: i32,
    #[serde(default)]
    char2: i32,
    #[serde(default)]
    sprite_id: i32,
    #[serde(default)]
    party: Vec<PartyMonInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct TrainerSnapshot {
    #[allow(dead_code)]
    pub slot: u16,
    pub trainer_name: String,
    pub location: String,
    pub pokedex_seen: Option<u32>,
    pub pokedex_caught: Option<u32>,
    #[allow(dead_code)]
    pub save_date: String,
    pub trainer_sprite_path: Option<PathBuf>,
    pub party: Vec<PartyMonInfo>,
}

#[derive(Debug, Clone)]
pub struct SlotNfoInfo {
    pub name: String,
    pub seen: Option<u32>,
    pub caught: Option<u32>,
    pub location: String,
    pub sprite_id: i32,
    pub date_raw: String,
}

pub fn parse_reloaded_nfo(bytes: &[u8]) -> Option<SlotNfoInfo> {
    // `.nfo` puede usar ASCII/Windows-1252 o UTF-8; decodificamos tolerando Latin-1.
    let text: String = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    let lines: Vec<String> = text
        .lines()
        .map(|l| l.trim().to_string())
        .collect();
    if lines.is_empty() || lines[0].is_empty() {
        return None;
    }
    let date_raw = lines
        .get(6)
        .map(|d| {
            if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) {
                format!("{}/{}/{}", &d[6..8], &d[4..6], &d[0..4])
            } else {
                d.clone()
            }
        })
        .unwrap_or_default();

    Some(SlotNfoInfo {
        name: lines[0].clone(),
        seen: lines.get(1).and_then(|s| s.parse().ok()),
        caught: lines.get(2).and_then(|s| s.parse().ok()),
        location: lines.get(3).cloned().unwrap_or_default(),
        sprite_id: lines.get(4).and_then(|s| s.parse().ok()).unwrap_or(-1),
        date_raw,
    })
}

fn game_root(game_path: &Path) -> PathBuf {
    if game_path.is_file() {
        game_path.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
    } else {
        game_path.to_path_buf()
    }
}

/// Resuelve el sprite de entrenador real en `/game/data/`.
/// Nunca inventa entrenadores aleatorios si aún no se ha capturado el `launcher_card`.
fn resolve_trainer_sprite(
    data_dir: &Path,
    slot: u16,
    card_matches: bool,
    prota_index: i32,
    prota_vestuario: i32,
    char2: i32,
) -> Option<PathBuf> {
    if !card_matches {
        return None;
    }
    let partidas_dir = data_dir.join("partidas");
    let trainer_dir = data_dir.join("trainer");

    // Personaje personalizado (`prota_index == 10`): usar sprite vivo exportado desde OpenGMK.
    if prota_index == 10 {
        let slot_png = partidas_dir.join(format!("launcher_trainer_{}.png", slot));
        if slot_png.is_file() {
            return Some(slot_png);
        }
        let exported = partidas_dir.join("launcher_trainer.png");
        if exported.is_file() {
            return Some(exported);
        }
        if char2 > 0 {
            let custom_gif = trainer_dir.join(format!("{}.gif", char2));
            if custom_gif.is_file() {
                return Some(custom_gif);
            }
        }
        return None;
    }

    // Protagonistas base (`prota_index` 0..=9 -> `trainer/{1000 + prota_index}[_vestuario].gif`).
    if (0..=9).contains(&prota_index) {
        let base_id = 1000 + prota_index;
        if prota_vestuario > 1 {
            let outfit_gif = trainer_dir.join(format!("{}_{}.gif", base_id, prota_vestuario));
            if outfit_gif.is_file() {
                return Some(outfit_gif);
            }
        }
        let base_gif = trainer_dir.join(format!("{}.gif", base_id));
        if base_gif.is_file() {
            return Some(base_gif);
        }
    }

    let slot_png = partidas_dir.join(format!("launcher_trainer_{}.png", slot));
    if slot_png.is_file() {
        return Some(slot_png);
    }
    let exported = partidas_dir.join("launcher_trainer.png");
    if exported.is_file() {
        return Some(exported);
    }
    None
}

/// Resuelve el sprite Pokémon priorizando la caché propia del launcher (1..=1025)
/// y luego `/game/data/pkmn_shiny/` o `/game/data/pkmn/` (evitando fondos de `/caja/`).
pub fn resolve_pokemon_sprite(data_dir: &Path, species: i32, shiny: bool) -> Option<PathBuf> {
    if species <= 0 {
        return None;
    }
    if let Some(owned) = crate::pkmn_sprites::local_sprite_path(species, shiny) {
        return Some(owned);
    }
    if shiny {
        let p = data_dir.join("pkmn_shiny").join(format!("{}.gif", species));
        if p.is_file() {
            return Some(p);
        }
    }
    let normal = data_dir.join("pkmn").join(format!("{}.gif", species));
    if normal.is_file() {
        return Some(normal);
    }
    None
}

impl TrainerSnapshot {
    pub fn load_for_slot(game_path: &Path, slot: u16) -> Self {
        let root = game_root(game_path);
        let data_dir = root.join("data");
        let partidas_dir = data_dir.join("partidas");

        let nfo = fs::read(partidas_dir.join(format!("reloaded{}.nfo", slot)))
            .ok()
            .and_then(|b| parse_reloaded_nfo(&b));

        let card: Option<LauncherCardJson> = fs::read_to_string(partidas_dir.join(format!("launcher_card_{}.json", slot)))
            .ok()
            .or_else(|| fs::read_to_string(partidas_dir.join("launcher_card.json")).ok())
            .and_then(|s| serde_json::from_str(&s).ok());

        let card_matches = match (&card, &nfo) {
            (Some(c), _) if c.slot == slot => true,
            (Some(c), Some(n)) if c.slot == 0 && c.trainer_name.eq_ignore_ascii_case(&n.name) => true,
            (Some(c), None) if !c.trainer_name.trim().is_empty() => true,
            _ => false,
        };

        let trainer_name = if card_matches {
            card.as_ref()
                .map(|c| c.trainer_name.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| nfo.as_ref().map(|n| n.name.clone()))
                .unwrap_or_else(|| format!("Entrenador #{}", slot))
        } else {
            nfo.as_ref()
                .map(|n| n.name.clone())
                .unwrap_or_else(|| format!("Entrenador #{}", slot))
        };

        let prota_index = if card_matches {
            card.as_ref().map(|c| c.prota_index).unwrap_or(-1)
        } else {
            -1
        };
        let prota_vestuario = if card_matches {
            card.as_ref().map(|c| c.prota_vestuario).unwrap_or(1)
        } else {
            1
        };
        let char2 = if card_matches {
            card.as_ref().map(|c| c.char2).unwrap_or(0)
        } else {
            0
        };
        let _sprite_id = if card_matches {
            card.as_ref().map(|c| c.sprite_id).unwrap_or(-1)
        } else {
            nfo.as_ref().map(|n| n.sprite_id).unwrap_or(-1)
        };

        let party = if card_matches {
            card.map(|c| {
                c.party
                    .into_iter()
                    .take(6)
                    .filter(|m| m.species > 0)
                    .collect()
            })
            .unwrap_or_default()
        } else {
            Vec::new()
        };

        let trainer_sprite_path = resolve_trainer_sprite(
            &data_dir,
            slot,
            card_matches,
            prota_index,
            prota_vestuario,
            char2,
        );

        TrainerSnapshot {
            slot,
            trainer_name,
            location: nfo.as_ref().map(|n| n.location.clone()).unwrap_or_default(),
            pokedex_seen: nfo.as_ref().and_then(|n| n.seen),
            pokedex_caught: nfo.as_ref().and_then(|n| n.caught),
            save_date: nfo.as_ref().map(|n| n.date_raw.clone()).unwrap_or_default(),
            trainer_sprite_path,
            party,
        }
    }
}

struct CachedFrame {
    texture: TextureHandle,
    delay_secs: f64,
}

struct CachedSprite {
    modified: Option<SystemTime>,
    frames: Vec<CachedFrame>,
    total_duration: f64,
    size: [usize; 2],
}

const MAX_SPRITE_CACHE_ENTRIES: usize = 64;
const STAT_THROTTLE: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct SpriteAnimatorCache {
    entries: HashMap<PathBuf, Option<CachedSprite>>,
    started_at: HashMap<PathBuf, f64>,
    last_stat_check: HashMap<PathBuf, Instant>,
    lru_order: VecDeque<PathBuf>,
}

impl SpriteAnimatorCache {
    pub fn clear(&mut self) {
        self.entries.clear();
        self.started_at.clear();
        self.last_stat_check.clear();
        self.lru_order.clear();
    }

    pub fn reset_play_once(&mut self) {
        self.started_at.clear();
    }

    fn touch_lru(&mut self, path: &Path) {
        if let Some(pos) = self.lru_order.iter().position(|p| p == path) {
            self.lru_order.remove(pos);
        }
        self.lru_order.push_back(path.to_path_buf());
        while self.lru_order.len() > MAX_SPRITE_CACHE_ENTRIES {
            if let Some(evict) = self.lru_order.pop_front() {
                self.entries.remove(&evict);
                self.started_at.remove(&evict);
                self.last_stat_check.remove(&evict);
            }
        }
    }

    /// Devuelve `(TextureId, [w, h], sigue_animando)`.
    /// Si `loop_anim == false` (ej. GIF de entrenador), se reproduce una sola vez y queda pausado en el último frame.
    pub fn get_texture(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        time_secs: f64,
        loop_anim: bool,
    ) -> Option<(egui::TextureId, [usize; 2], bool)> {
        let now = Instant::now();
        let should_stat = !self.entries.contains_key(path)
            || self
                .last_stat_check
                .get(path)
                .map(|prev| now.duration_since(*prev) >= STAT_THROTTLE)
                .unwrap_or(true);

        if should_stat {
            let modified = fs::metadata(path).ok().and_then(|m| m.modified().ok());
            self.last_stat_check.insert(path.to_path_buf(), now);
            let needs_reload = match self.entries.get(path) {
                Some(Some(cached)) => cached.modified != modified,
                Some(None) => false,
                None => true,
            };
            if needs_reload {
                let loaded = decode_sprite_to_textures(ctx, path, modified);
                self.entries.insert(path.to_path_buf(), loaded);
                self.started_at.remove(path);
            }
        }
        self.touch_lru(path);

        let sprite = self.entries.get(path)?.as_ref()?;
        if sprite.frames.is_empty() {
            return None;
        }
        if sprite.frames.len() == 1 || sprite.total_duration <= 0.0 {
            return Some((sprite.frames[0].texture.id(), sprite.size, false));
        }

        let start = *self.started_at.entry(path.to_path_buf()).or_insert(time_secs);
        let elapsed = (time_secs - start).max(0.0);

        if !loop_anim && elapsed >= sprite.total_duration {
            let last = sprite.frames.last()?;
            return Some((last.texture.id(), sprite.size, false));
        }

        let mut t = if loop_anim {
            elapsed % sprite.total_duration
        } else {
            elapsed
        };
        for frame in &sprite.frames {
            if t <= frame.delay_secs {
                return Some((frame.texture.id(), sprite.size, true));
            }
            t -= frame.delay_secs;
        }
        let last = sprite.frames.last()?;
        Some((last.texture.id(), sprite.size, loop_anim))
    }
}

fn decode_sprite_to_textures(
    ctx: &egui::Context,
    path: &Path,
    modified: Option<SystemTime>,
) -> Option<CachedSprite> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "png" {
        let file = File::open(path).ok()?;
        let decoder = png::Decoder::new(BufReader::new(file));
        let mut reader = decoder.read_info().ok()?;
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).ok()?;
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
            png::ColorType::Rgb => buf[..info.buffer_size()]
                .chunks_exact(3)
                .flat_map(|c| [c[0], c[1], c[2], 255])
                .collect(),
            _ => return None,
        };
        let w = info.width as usize;
        let h = info.height as usize;
        let img = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
        let tex = ctx.load_texture(path.to_string_lossy(), img, TextureOptions::NEAREST);
        return Some(CachedSprite {
            modified,
            frames: vec![CachedFrame {
                texture: tex,
                delay_secs: 1.0,
            }],
            total_duration: 1.0,
            size: [w, h],
        });
    }

    if ext == "gif" {
        let file = File::open(path).ok()?;
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = opts.read_info(BufReader::new(file)).ok()?;
        let width = decoder.width() as usize;
        let height = decoder.height() as usize;
        if width == 0 || height == 0 {
            return None;
        }
        let mut canvas = vec![0u8; width * height * 4];
        let mut frames = Vec::new();
        let mut total_duration = 0.0f64;

        while let Some(frame) = decoder.read_next_frame().ok()? {
            if frame.dispose == gif::DisposalMethod::Background {
                canvas.fill(0);
            }
            let fw = frame.width as usize;
            let fh = frame.height as usize;
            let fx = frame.left as usize;
            let fy = frame.top as usize;
            for y in 0..fh {
                let dy = fy + y;
                if dy >= height {
                    break;
                }
                for x in 0..fw {
                    let dx = fx + x;
                    if dx >= width {
                        break;
                    }
                    let si = (y * fw + x) * 4;
                    let di = (dy * width + dx) * 4;
                    if si + 3 < frame.buffer.len() && frame.buffer[si + 3] > 0 {
                        canvas[di..di + 4].copy_from_slice(&frame.buffer[si..si + 4]);
                    }
                }
            }

            let delay_secs = ((frame.delay.max(6)) as f64) * 0.01;
            total_duration += delay_secs;
            let img = ColorImage::from_rgba_unmultiplied([width, height], &canvas);
            let tex = ctx.load_texture(
                format!("{}#{}", path.display(), frames.len()),
                img,
                TextureOptions::NEAREST,
            );
            frames.push(CachedFrame {
                texture: tex,
                delay_secs,
            });
            if frames.len() >= 48 {
                break;
            }
        }
        if frames.is_empty() {
            return None;
        }
        return Some(CachedSprite {
            modified,
            frames,
            total_duration,
            size: [width, height],
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_nfo_and_load_snapshot_resolves_party_and_sprites() {
        let base = std::env::temp_dir().join("reloaded_trainer_card_test_v1");
        let _ = fs::remove_dir_all(&base);
        let partidas = base.join("data").join("partidas");
        let pkmn = base.join("data").join("pkmn");
        let trainer = base.join("data").join("trainer");
        fs::create_dir_all(&partidas).unwrap();
        fs::create_dir_all(&pkmn).unwrap();
        fs::create_dir_all(&trainer).unwrap();

        fs::write(
            partidas.join("reloaded2.nfo"),
            "Angelo\n81\n23\nCalle Victoria\n5583\n447\n20261127\n",
        )
        .unwrap();
        fs::write(
            partidas.join("launcher_card_2.json"),
            r#"{"slot":2,"trainer_name":"Angelo","prota_index":1,"prota_vestuario":1,"sprite_id":1001,"party":[{"species":6,"level":55,"shiny":false},{"species":25,"level":42,"shiny":true}]}"#,
        )
        .unwrap();
        fs::write(trainer.join("1001.gif"), b"GIF89a").unwrap();
        fs::write(pkmn.join("6.gif"), b"GIF89a").unwrap();

        let snap = TrainerSnapshot::load_for_slot(&base, 2);
        assert_eq!(snap.slot, 2);
        assert_eq!(snap.trainer_name, "Angelo");
        assert_eq!(snap.location, "Calle Victoria");
        assert_eq!(snap.save_date, "27/11/2026");
        assert_eq!(snap.party.len(), 2);
        assert_eq!(snap.party[0].species, 6);
        assert_eq!(snap.party[1].level, 42);
        assert_eq!(
            snap.trainer_sprite_path.as_deref(),
            Some(trainer.join("1001.gif").as_path())
        );
        assert!(resolve_pokemon_sprite(&base.join("data"), 6, false).is_some());

        let _ = fs::remove_dir_all(&base);
    }
}
