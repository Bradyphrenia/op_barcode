//! Vergleich mit dem Python-Original.
//!
//! Die erwarteten Werte in `tests/fixtures` wurden mit den Klassen aus
//! `mainwindow/m_window.py` und `data/import_ep.py` erzeugt.

use barcode_rust::barcode::BarcodeProcessor;
use barcode_rust::search::ArticleSearch;
use serde_json::Value;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn decoding_matches_python() {
    let p = BarcodeProcessor::new();
    let cases = fixture("decode_expected.json");
    for case in cases.as_array().unwrap() {
        let input = case["in"].as_str().unwrap();
        let got = p.process_barcode(input);
        if case["ok"].as_bool().unwrap() {
            let d = got.unwrap_or_else(|e| panic!("{input}: Python ok, Rust Fehler {e}"));
            assert_eq!(d.gtin, case["gtin"].as_str().unwrap(), "GTIN für {input}");
            assert_eq!(
                d.expires,
                case["expires"].as_str().unwrap(),
                "Ablauf für {input}"
            );
            assert_eq!(
                d.serial,
                case["serial"].as_str().unwrap(),
                "Seriennummer für {input}"
            );
            assert_eq!(
                d.valid,
                case["valid"].as_bool().unwrap(),
                "i.O. für {input}"
            );
        } else {
            assert!(got.is_err(), "{input}: Python Fehler, Rust {got:?}");
        }
    }
}

/// Braucht die große Artikeldatei; ohne sie wird der Test übersprungen.
/// Pfad: Umgebungsvariable `EP_ARTIKEL_JSON`, sonst der Eintrag in `json_file.cfg`.
#[test]
fn lookup_matches_python() {
    let path = std::env::var("EP_ARTIKEL_JSON").unwrap_or_else(|_| {
        barcode_rust::config::ConfigFile::at(format!(
            "{}/json_file.cfg",
            env!("CARGO_MANIFEST_DIR")
        ))
        .read()
        .unwrap_or_default()
    });
    if !std::path::Path::new(&path).exists() {
        eprintln!("Artikeldatei {path} fehlt – Test übersprungen");
        return;
    }
    let search = ArticleSearch::try_load(&path).unwrap();
    let p = BarcodeProcessor::new();
    let cases = fixture("lookup_expected.json");
    let mut mismatches = Vec::new();
    for case in cases.as_array().unwrap() {
        let kind = case[0].as_str().unwrap();
        let term = case[1].as_str().unwrap();
        let expected = case[2].as_str().unwrap();
        let got = if kind == "gtin" {
            search.search_refnumber(term)
        } else {
            search.search_gtin(term)
        };
        let got = got.unwrap_or_else(|_| "EXC:IndexError".to_string());
        if got != expected {
            mismatches.push(format!("{kind} {term}: Python {expected:?}, Rust {got:?}"));
            continue;
        }
        if kind == "ref" {
            let valid = p.gtin_validator.validate_gtin(&got);
            let valid = match valid {
                Ok(v) => Value::Bool(v),
                Err(_) => Value::String("error".into()),
            };
            if valid != case[3] {
                mismatches.push(format!(
                    "i.O. für ref {term}: Python {}, Rust {valid}",
                    case[3]
                ));
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} Abweichungen:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[test]
fn set_order_matches_python() {
    let cases = fixture("set_order.json");
    for case in cases.as_array().unwrap() {
        let inserted: Vec<usize> = serde_json::from_value(case[0].clone()).unwrap();
        let expected: Vec<usize> = serde_json::from_value(case[1].clone()).unwrap();
        assert_eq!(
            barcode_rust::search::python_set_order(&inserted),
            expected,
            "{} Nummern",
            inserted.len()
        );
    }
}
