use eframe::egui::Color32;

pub const TYPES: [(&str, Color32); 18] = [
    ("Normal", Color32::from_rgb(168, 167, 122)),
    ("Fuego", Color32::from_rgb(238, 129, 48)),
    ("Agua", Color32::from_rgb(99, 144, 240)),
    ("Planta", Color32::from_rgb(122, 199, 76)),
    ("Eléctrico", Color32::from_rgb(247, 208, 44)),
    ("Hielo", Color32::from_rgb(150, 217, 214)),
    ("Lucha", Color32::from_rgb(194, 46, 40)),
    ("Veneno", Color32::from_rgb(163, 62, 161)),
    ("Tierra", Color32::from_rgb(226, 191, 101)),
    ("Volador", Color32::from_rgb(169, 143, 243)),
    ("Psíquico", Color32::from_rgb(249, 85, 135)),
    ("Bicho", Color32::from_rgb(166, 185, 26)),
    ("Roca", Color32::from_rgb(182, 161, 54)),
    ("Fantasma", Color32::from_rgb(115, 87, 151)),
    ("Dragón", Color32::from_rgb(111, 53, 252)),
    ("Siniestro", Color32::from_rgb(112, 87, 70)),
    ("Acero", Color32::from_rgb(183, 183, 206)),
    ("Hada", Color32::from_rgb(214, 133, 173)),
];

// Orden de índices:
// 0:Normal, 1:Fuego, 2:Agua, 3:Planta, 4:Eléctrico, 5:Hielo, 6:Lucha, 7:Veneno, 8:Tierra,
// 9:Volador, 10:Psíquico, 11:Bicho, 12:Roca, 13:Fantasma, 14:Dragón, 15:Siniestro, 16:Acero, 17:Hada
#[rustfmt::skip]
const CHART: [[f32; 18]; 18] = [
    // Nor  Fue  Agu  Pla  Ele  Hie  Luc  Ven  Tie  Vol  Psi  Bic  Roc  Fan  Dra  Sin  Ace  Had
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, 1.0, 1.0, 0.5, 1.0], // 0 Normal
    [1.0, 0.5, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 1.0, 2.0, 1.0], // 1 Fuego
    [1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0, 1.0], // 2 Agua
    [1.0, 0.5, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 0.5, 1.0, 0.5, 1.0], // 3 Planta
    [1.0, 1.0, 2.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0], // 4 Eléctrico
    [1.0, 0.5, 0.5, 2.0, 1.0, 0.5, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0], // 5 Hielo
    [2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 2.0, 0.0, 1.0, 2.0, 2.0, 0.5], // 6 Lucha
    [1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 1.0, 0.5, 0.5, 1.0, 1.0, 0.0, 2.0], // 7 Veneno
    [1.0, 2.0, 1.0, 0.5, 2.0, 1.0, 1.0, 2.0, 1.0, 0.0, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 2.0, 1.0], // 8 Tierra
    [1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0], // 9 Volador
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0, 0.5, 1.0], // 10 Psíquico
    [1.0, 0.5, 1.0, 2.0, 1.0, 1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 0.5, 1.0, 2.0, 0.5, 0.5], // 11 Bicho
    [1.0, 2.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 0.5, 2.0, 1.0, 2.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0], // 12 Roca
    [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 1.0], // 13 Fantasma
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 0.5, 0.0], // 14 Dragón
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 0.5, 1.0, 0.5], // 15 Siniestro
    [1.0, 0.5, 0.5, 1.0, 0.5, 2.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.0, 1.0, 1.0, 0.5, 2.0], // 16 Acero
    [1.0, 0.5, 1.0, 1.0, 1.0, 1.0, 2.0, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 0.5, 1.0], // 17 Hada
];

#[allow(dead_code)]
pub fn single_effectiveness(atk: usize, def: usize) -> f32 {
    CHART[atk][def]
}

pub fn dual_effectiveness(atk: usize, def1: usize, def2: Option<usize>) -> f32 {
    let m1 = CHART[atk][def1];
    match def2 {
        Some(d2) if d2 != def1 => m1 * CHART[atk][d2],
        _ => m1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_chart_multipliers() {
        // Fuego (1) vs Planta (3) + Acero (16) = 4.0
        assert_eq!(dual_effectiveness(1, 3, Some(16)), 4.0);
        // Eléctrico (4) vs Tierra (8) = 0.0
        assert_eq!(single_effectiveness(4, 8), 0.0);
        // Dragón (14) vs Hada (17) = 0.0
        assert_eq!(single_effectiveness(14, 17), 0.0);
    }
}

