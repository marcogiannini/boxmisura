//! Preferenze: tema e lingua. Nella versione portabile (file `portable` accanto
//! all'eseguibile) restano nella cartella del programma.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub light: bool,
    /// `None` = lingua del sistema.
    pub english: Option<bool>,
    pub studio: Studio,
}

/// Intestazione dei PDF: vale per tutti i progetti.
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]
pub struct Studio {
    pub name: String,
    /// Indirizzo e recapiti, una riga ciascuno.
    pub lines: String,
    /// Percorso dell'immagine scelta come logo.
    pub logo: Option<PathBuf>,
}

fn path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if dir.join("portable").exists() {
        return Some(dir.join("boxmisura.json"));
    }
    Some(dirs::config_dir()?.join("boxmisura").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let (Some(p), Ok(b)) = (path(), serde_json::to_vec_pretty(self)) {
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).ok();
            }
            std::fs::write(p, b).ok();
        }
    }
}
