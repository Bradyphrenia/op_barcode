//! Suche GTIN ⇄ Referenznummer in der EP_ARTIKEL-json-Datei.
//! Entspricht `OptimizedJsonSearcher` und `init_search` aus `data/import_ep.py`,
//! einschließlich der Rückfall-Suche über alle Texte eines Artikels.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use log::{error, info, warn};
use serde_json::Value;

use crate::pystr::{len, splitlines};

const LOG: &str = "data.import_ep";

/// Fehler beim Herauslesen eines Kennzeichens (in Python: `IndexError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchError(pub String);

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SearchError {}

/// Fehler beim Laden der json-Datei.
#[derive(Debug)]
pub enum LoadError {
    NotFound(String),
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotFound(p) => write!(f, "File not found: {p}"),
            LoadError::Io(e) => write!(f, "Error reading JSON file: {e}"),
            LoadError::Json(e) => write!(f, "Invalid JSON format: {e}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// Durchsuchbare Artikeldaten mit vorberechneten Indizes.
#[derive(Debug)]
pub struct ArticleSearch {
    roots: Vec<Value>,
    gtin_index: HashMap<String, usize>,
    ref_index: HashMap<String, usize>,
    /// Suchbegriff (klein geschrieben) → Nummern der Artikel, in denen er vorkommt.
    term_index: HashMap<String, Vec<usize>>,
    /// Suchbegriffe in der Reihenfolge, in der sie zuerst gefunden wurden.
    term_order: Vec<String>,
}

/// `str(wert)` wie in Python.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

impl ArticleSearch {
    /// Leere Daten (wie `init_search` nach einem Fehler: `{}`).
    pub fn empty() -> Self {
        Self::from_value(Value::Object(Default::default()))
    }

    /// Liest die json-Datei; bei Fehlern wird protokolliert und leere Daten geliefert.
    pub fn load(path: &str) -> Self {
        match Self::try_load(path) {
            Ok(s) => s,
            Err(e) => {
                match &e {
                    LoadError::Json(_) => {
                        error!(target: "root", "Ungültiges JSON-Format in Suchdatei: {e}")
                    }
                    _ => {
                        error!(target: "root", "Unerwarteter Fehler beim Laden der Suchdatei: {e}")
                    }
                }
                Self::empty()
            }
        }
    }

    /// Liest die json-Datei und baut die Indizes.
    pub fn try_load(path: &str) -> Result<Self, LoadError> {
        if !Path::new(path).exists() {
            error!(target: LOG, "File not found: {path}");
            return Err(LoadError::NotFound(path.to_string()));
        }
        info!(target: LOG, "Reading JSON file: {path}");
        let text = std::fs::read_to_string(path).map_err(|e| {
            error!(target: LOG, "Error reading JSON file {path}: {e}");
            LoadError::Io(e)
        })?;
        let data: Value = serde_json::from_str(&text).map_err(|e| {
            error!(target: LOG, "Invalid JSON format in {path}: {e}");
            LoadError::Json(e)
        })?;
        Ok(Self::from_value(data))
    }

    /// Baut die Suche aus bereits gelesenen json-Daten.
    pub fn from_value(data: Value) -> Self {
        let roots = Self::find_root_elements(data);
        let mut s = ArticleSearch {
            roots,
            gtin_index: HashMap::new(),
            ref_index: HashMap::new(),
            term_index: HashMap::new(),
            term_order: Vec::new(),
        };
        s.build_indexes();
        s
    }

    /// Anzahl der Artikel.
    pub fn article_count(&self) -> usize {
        self.roots
            .iter()
            .filter(|r| r.as_object().is_some_and(|o| !o.is_empty()))
            .count()
    }

    fn find_root_elements(data: Value) -> Vec<Value> {
        match data {
            Value::Array(items) => items,
            Value::Object(map) => {
                let key = map.iter().find_map(|(k, v)| match v {
                    Value::Array(a) if a.first().is_some_and(Value::is_object) => Some(k.clone()),
                    _ => None,
                });
                match key {
                    Some(k) => {
                        let mut map = map;
                        match map.shift_remove(&k) {
                            Some(Value::Array(a)) => a,
                            _ => unreachable!(),
                        }
                    }
                    None => vec![Value::Object(map)],
                }
            }
            other => vec![other],
        }
    }

    fn add_term(&mut self, term: String, idx: usize) {
        match self.term_index.get_mut(&term) {
            Some(list) => {
                if list.last() != Some(&idx) {
                    list.push(idx);
                }
            }
            None => {
                self.term_order.push(term.clone());
                self.term_index.insert(term, vec![idx]);
            }
        }
    }

    fn build_indexes(&mut self) {
        info!(target: LOG, "Erstelle Such-Indizes...");
        let roots = std::mem::take(&mut self.roots);
        for (idx, root) in roots.iter().enumerate() {
            let gtin = Self::extract_direct(root, "UDI");
            let reference = Self::extract_direct(root, "(REF)");
            if !gtin.is_empty() {
                let g = gtin.to_lowercase();
                self.gtin_index.insert(g.clone(), idx);
                self.add_term(g, idx);
            }
            if !reference.is_empty() {
                let r = reference.to_lowercase();
                self.ref_index.insert(r.clone(), idx);
                self.add_term(r, idx);
            }
            self.index_all_strings(root, idx, 3, 0);
        }
        self.roots = roots;
        info!(
            target: LOG,
            "Indizes erstellt: {} GTINs, {} Referenzen",
            self.gtin_index.len(),
            self.ref_index.len()
        );
    }

    /// Direkte Suche in der Struktur (Unterobjekt mit passendem Schlüssel und `ARI_Artikelkennzeichen`).
    fn extract_direct(element: &Value, pattern: &str) -> String {
        let Some(obj) = element.as_object() else {
            return String::new();
        };
        for value in obj.values() {
            if let Value::Object(sub) = value {
                for sub_key in sub.keys() {
                    if sub_key.contains(pattern)
                        && let Some(v) = sub.get("ARI_Artikelkennzeichen")
                    {
                        return py_str(v);
                    }
                }
            }
        }
        String::new()
    }

    fn index_all_strings(&mut self, obj: &Value, idx: usize, max_depth: usize, depth: usize) {
        if depth > max_depth {
            return;
        }
        match obj {
            Value::Object(map) => {
                for (key, value) in map {
                    let key_str = key.to_lowercase();
                    if len(&key_str) > 2 {
                        self.add_term(key_str, idx);
                    }
                    self.index_all_strings(value, idx, max_depth, depth + 1);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.index_all_strings(item, idx, max_depth, depth + 1);
                }
            }
            other => {
                let s = py_str(other).to_lowercase();
                if len(&s) > 2 {
                    self.add_term(s, idx);
                }
            }
        }
    }

    /// Referenznummer zu einer GTIN.
    pub fn search_refnumber(&self, gtin: &str) -> Result<String, SearchError> {
        info!(target: LOG, "Suche nach GTIN: {gtin}");
        if let Some(&idx) = self.gtin_index.get(&gtin.to_lowercase()) {
            let reference = Self::extract_direct(&self.roots[idx], "(REF)");
            if !reference.is_empty() {
                info!(target: LOG, "Referenznummer gefunden (Index): {reference}");
                return Ok(reference);
            }
        }
        self.fallback_search(gtin, "(REF)", "Referenznummer")
    }

    /// GTIN zu einer Referenznummer.
    pub fn search_gtin(&self, reference: &str) -> Result<String, SearchError> {
        info!(target: LOG, "Suche nach Ref-Nr.: {reference}");
        if let Some(&idx) = self.ref_index.get(&reference.to_lowercase()) {
            let gtin = Self::extract_direct(&self.roots[idx], "UDI");
            if !gtin.is_empty() {
                info!(target: LOG, "GTIN gefunden (Index): {gtin}");
                return Ok(gtin);
            }
        }
        self.fallback_search(reference, "UDI", "GTIN")
    }

    /// Artikel, in denen der Suchbegriff vorkommt (exakt, sonst als Teil des ersten passenden Begriffs).
    /// Kommt ein Begriff in mehreren Artikeln vor, ist die Reihenfolge dieselbe wie im Python-Programm.
    pub fn search_in_dictionary(&self, search_term: &str) -> Vec<usize> {
        let term = search_term.to_lowercase();
        if let Some(list) = self.term_index.get(&term) {
            return python_set_order(list);
        }
        for indexed in &self.term_order {
            if indexed.contains(term.as_str()) {
                return python_set_order(&self.term_index[indexed]);
            }
        }
        Vec::new()
    }

    /// Der Artikel mit dieser Nummer.
    pub fn article(&self, idx: usize) -> Option<&Value> {
        self.roots.get(idx)
    }

    fn fallback_search(
        &self,
        search_term: &str,
        marker: &str,
        identifier_type: &str,
    ) -> Result<String, SearchError> {
        let found = self.search_in_dictionary(search_term);
        if found.is_empty() {
            warn!(target: LOG, "Keine Einträge gefunden für {identifier_type}-Suche: {search_term}");
            return Ok(String::new());
        }
        info!(target: LOG, "Gefunden: {} Einträge für {search_term}", found.len());
        for idx in found {
            let json = serde_json::to_string_pretty(&self.roots[idx]).unwrap_or_default();
            let result = Self::extract_from_json(&json, marker)?;
            if !result.is_empty() {
                info!(target: LOG, "{identifier_type} gefunden: {result}");
                return Ok(result);
            }
        }
        warn!(target: LOG, "Keine {identifier_type} im gefundenen Eintrag für: {search_term}");
        Ok(String::new())
    }

    /// Zeilenweise Suche im eingerückten json-Text: Zeile mit `marker`, darauf folgt
    /// `"ARI_Artikelkennzeichen": "…"`.
    fn extract_from_json(json: &str, marker: &str) -> Result<String, SearchError> {
        let lines = splitlines(json);
        for (i, line) in lines.iter().enumerate() {
            if line.contains(marker) && i + 1 < lines.len() {
                let next = lines[i + 1].trim();
                if next.starts_with("\"ARI_Artikelkennzeichen\":") {
                    return next
                        .split('"')
                        .nth(3)
                        .map(str::to_string)
                        .ok_or_else(|| SearchError("list index out of range".into()));
                }
            }
        }
        Ok(String::new())
    }
}

/// Reihenfolge, in der Python ein `set` aus diesen Artikelnummern durchläuft
/// (Nachbildung der Hashtabelle von CPython: Zahlen hashen auf sich selbst,
/// lineare Probe über 9 Plätze, dann Störung; Vergrößerung bei 3/5 Füllung).
/// `inserted` sind die Nummern in der Reihenfolge, in der sie hinzugefügt wurden.
pub fn python_set_order(inserted: &[usize]) -> Vec<usize> {
    const LINEAR_PROBES: usize = 9;
    const PERTURB_SHIFT: u32 = 5;
    const MIN_SIZE: usize = 8;

    fn insert_clean(table: &mut [Option<usize>], key: usize) {
        let mask = table.len() - 1;
        let mut perturb = key;
        let mut i = key & mask;
        loop {
            if table[i].is_none() {
                table[i] = Some(key);
                return;
            }
            if i + LINEAR_PROBES <= mask {
                for j in 1..=LINEAR_PROBES {
                    if table[i + j].is_none() {
                        table[i + j] = Some(key);
                        return;
                    }
                }
            }
            perturb >>= PERTURB_SHIFT;
            i = (i.wrapping_mul(5).wrapping_add(1).wrapping_add(perturb)) & mask;
        }
    }

    if inserted.len() <= 1 {
        return inserted.to_vec();
    }
    let mut table: Vec<Option<usize>> = vec![None; MIN_SIZE];
    let mut used = 0usize;
    // `inserted` enthält jede Nummer nur einmal (siehe `add_term`).
    for &key in inserted {
        insert_clean(&mut table, key);
        used += 1;
        let mask = table.len() - 1;
        if used * 5 >= mask * 3 {
            let min_used = if used > 50_000 { used * 2 } else { used * 4 };
            let mut new_size = MIN_SIZE;
            while new_size <= min_used {
                new_size <<= 1;
            }
            let mut new_table = vec![None; new_size];
            for k in table.iter().flatten() {
                insert_clean(&mut new_table, *k);
            }
            table = new_table;
        }
    }
    table.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn set_order_like_cpython() {
        // Werte aus Python: list({...}) nach add() in dieser Reihenfolge
        assert_eq!(python_set_order(&[3, 5000]), vec![5000, 3]);
        assert_eq!(python_set_order(&[1, 2, 3]), vec![1, 2, 3]);
    }

    fn sample() -> ArticleSearch {
        ArticleSearch::from_value(json!({"EP_ARTIKEL": [
            {"ArtikelTyp": "Knie-Komponente", "AEP_Hersteller": "DePuy",
             "ARTIKELIDENTIFIKATION": [
                {"ImplantatTyp": "EP", "ARI_KennzeichenTyp": "UDI", "ARI_Artikelkennzeichen": "10603295064923"},
                {"ImplantatTyp": "EP", "ARI_KennzeichenTyp": "Reference (REF)", "ARI_Artikelkennzeichen": "1581-60-000"}]},
            {"ArtikelTyp": "Hüft-Komponente", "AEP_Hersteller": "Mathys",
             "ARTIKELIDENTIFIKATION": [
                {"ImplantatTyp": "EP", "ARI_KennzeichenTyp": "Reference (REF)", "ARI_Artikelkennzeichen": "880-010/50"},
                {"ImplantatTyp": "EP", "ARI_KennzeichenTyp": "UDI", "ARI_Artikelkennzeichen": "04026575247370"}]}
        ]}))
    }

    #[test]
    fn finds_both_directions() {
        let s = sample();
        assert_eq!(s.search_refnumber("04026575247370").unwrap(), "880-010/50");
        assert_eq!(s.search_gtin("1581-60-000").unwrap(), "10603295064923");
        assert_eq!(s.search_gtin("880-010/5").unwrap(), "04026575247370");
        assert_eq!(s.search_gtin("gibt-es-nicht").unwrap(), "");
    }

    #[test]
    fn empty_data_finds_nothing() {
        let s = ArticleSearch::empty();
        assert_eq!(s.search_refnumber("04026575247370").unwrap(), "");
        assert_eq!(s.article_count(), 0);
    }
}
