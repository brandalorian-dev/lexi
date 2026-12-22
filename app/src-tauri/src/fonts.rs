//! The fonts on this computer, for the style panel. The web API for this exists only in
//! Chromium.

use std::collections::BTreeSet;

/// The names of the font families, sorted, each once.
#[tauri::command(async)]
pub fn list_fonts() -> Vec<String> {
    let mut fonts = fontdb::Database::new();
    fonts.load_system_fonts();
    let names: BTreeSet<String> = fonts
        .faces()
        .filter_map(|face| face.families.first())
        .map(|(name, _)| name.clone())
        // Names that systems hide from their own lists.
        .filter(|name| !name.starts_with(['.', '@']))
        .collect();
    names.into_iter().collect()
}
