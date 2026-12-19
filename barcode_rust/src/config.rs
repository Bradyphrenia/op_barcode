//! Die Datei `json_file.cfg`: enthält nur den Pfad zur Artikel-json-Datei.

use std::path::PathBuf;

pub const CONFIG_FILE: &str = "json_file.cfg";

/// Ort der Konfigurationsdatei.
#[derive(Debug, Clone)]
pub struct ConfigFile {
    pub path: PathBuf,
}

impl ConfigFile {
    /// Die eigene Konfiguration hat Vorrang, auch bei Start aus dem Python-Projekt.
    pub fn locate() -> Self {
        if let Ok(exe) = std::env::current_exe() {
            for dir in exe.ancestors().skip(1).take(4) {
                let path = dir.join(CONFIG_FILE);
                if path.is_file() || dir.join("Cargo.toml").is_file() {
                    return Self::at(path);
                }
            }
        }
        Self::at(CONFIG_FILE)
    }

    pub fn at(path: impl Into<PathBuf>) -> Self {
        ConfigFile { path: path.into() }
    }

    /// Der eingetragene Pfad zur json-Datei.
    pub fn read(&self) -> std::io::Result<String> {
        let text = std::fs::read_to_string(&self.path)?;
        Ok(text.trim_end_matches(['\r', '\n']).to_string())
    }

    /// Trägt einen neuen Pfad ein.
    pub fn write(&self, json_path: &str) -> std::io::Result<()> {
        std::fs::write(&self.path, json_path)
    }
}
