//! Auswertung der Barcodes: GTIN, Ablaufdatum, Seriennummer, GTIN-Prüfung.
//! Entspricht den Klassen `GtinValidator`, `DateConverter` und `BarcodeProcessor`
//! aus `mainwindow/m_window.py`.

use std::fmt;

use chrono::NaiveDate;
use log::{debug, error, info, warn};

use crate::pystr::{len, slice, slice_from};

// Konstanten (Positionen im Barcode, gezählt ab 0 wie in Python)
pub const BARCODE_MIN_LENGTH: usize = 16;
pub const GTIN_START_POS: usize = 2;
pub const GTIN_END_POS: usize = 16;
pub const DJO_CODE_START: usize = 4;
pub const DJO_CODE_END: usize = 7;
pub const DJO_IDENTIFIER: &str = "888";
pub const STANDARD_EXPIRE_START: usize = 18;
pub const STANDARD_EXPIRE_END: usize = 24;
pub const STANDARD_SERIAL_START: usize = 26;
pub const DJO_EXPIRE_START_LONG: usize = 29;
pub const DJO_EXPIRE_END_LONG: usize = 35;
pub const DJO_EXPIRE_START_SHORT: usize = 28;
pub const DJO_EXPIRE_END_SHORT: usize = 34;
pub const DJO_SERIAL_START_LONG: usize = 18;
pub const DJO_SERIAL_END_LONG: usize = 27;
pub const DJO_SERIAL_END_SHORT: usize = 26;

/// Fehler bei der Barcode-Verarbeitung (in Python: `ValueError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BarcodeError {
    /// Leerer Barcode.
    Empty,
    /// Barcode kürzer als [`BARCODE_MIN_LENGTH`].
    TooShort(usize),
    /// In der GTIN steht ein Zeichen, das keine Ziffer ist.
    NotADigit(char),
}

impl fmt::Display for BarcodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BarcodeError::Empty => write!(f, "Leerer Barcode"),
            BarcodeError::TooShort(n) => write!(
                f,
                "Barcode zu kurz (Länge: {n}). Mindestlänge: {BARCODE_MIN_LENGTH} Zeichen"
            ),
            BarcodeError::NotADigit(c) => {
                write!(f, "invalid literal for int() with base 10: '{c}'")
            }
        }
    }
}

impl std::error::Error for BarcodeError {}

/// Ergebnis einer Barcode-Auswertung.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Decoded {
    pub gtin: String,
    /// Ablaufdatum als `JJJJ-MM-TT`, leer wenn keins oder ungültig.
    pub expires: String,
    pub serial: String,
    /// GTIN-Prüfung bestanden (Anzeige „i.O.“).
    pub valid: bool,
}

/// Prüfung von GTIN-Codes.
#[derive(Debug, Default, Clone, Copy)]
pub struct GtinValidator;

const LOG_GTIN: &str = "GtinValidator";
const LOG_DATE: &str = "DateConverter";
const LOG_PROC: &str = "BarcodeProcessor";

impl GtinValidator {
    /// Quersumme einer Ziffernfolge als Text.
    fn digit_sum(x: &str) -> Result<String, BarcodeError> {
        let mut sum: u64 = 0;
        for c in x.chars() {
            let d = c
                .to_digit(10)
                .filter(|_| c.is_ascii())
                .ok_or(BarcodeError::NotADigit(c))?;
            sum += u64::from(d);
        }
        Ok(sum.to_string())
    }

    /// Einheitliche GTIN-Prüfung mit Rückfall auf GTIN-13.
    pub fn validate_gtin(&self, gtin: &str) -> Result<bool, BarcodeError> {
        if self.check_gtin(gtin)? {
            return Ok(true);
        }
        let n = len(gtin);
        if n >= 13 {
            let gtin_13 = if n == 14 {
                slice_from(gtin, 1)
            } else {
                slice(gtin, 0, 13)
            };
            return Ok(self.validate_gtin13(&gtin_13));
        }
        Ok(false)
    }

    /// Prüfung über die wiederholte Quersumme der ersten 13 Stellen gegen die 14. Stelle.
    pub fn check_gtin(&self, gtin: &str) -> Result<bool, BarcodeError> {
        let mut number = slice(gtin, 0, 13);
        let check = slice(gtin, 13, 14);
        debug!(target: LOG_GTIN, "GTIN: {number}, Check: {check}");
        while len(&number) > 1 {
            number = Self::digit_sum(&number)?;
        }
        info!(target: LOG_GTIN, "Nummer: {number}, Prüfziffer: {check}");
        Ok(!number.is_empty() && number == check)
    }

    /// Prüft einen GTIN-13-Code über seine Prüfziffer.
    pub fn validate_gtin13(&self, gtin: &str) -> bool {
        let gtin: String = gtin.chars().filter(|&c| c != ' ' && c != '-').collect();
        if gtin.len() != 13 || !gtin.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        let check_digit = Self::calculate_gtin13_check_digit(&gtin[..12]);
        let last = gtin.as_bytes()[12] - b'0';
        info!(target: LOG_GTIN, "Nummer: {check_digit}, Prüfziffer: {last}");
        u32::from(last) == check_digit
    }

    /// Prüfziffer aus den ersten 12 Stellen eines GTIN-13.
    /// `gtin_12` muss aus genau 12 Ziffern bestehen.
    pub fn calculate_gtin13_check_digit(gtin_12: &str) -> u32 {
        assert_eq!(gtin_12.len(), 12, "GTIN-12 muss genau 12 Stellen haben");
        let total: u32 = gtin_12
            .bytes()
            .enumerate()
            .map(|(i, b)| u32::from(b - b'0') * if i % 2 == 0 { 1 } else { 3 })
            .sum();
        (10 - (total % 10)) % 10
    }
}

/// Umwandlung von Datumsangaben.
#[derive(Debug, Default, Clone, Copy)]
pub struct DateConverter;

impl DateConverter {
    /// Wandelt `JJMMTT` in `JJJJ-MM-TT` um; bei ungültigem Datum leer.
    pub fn convert_date(&self, date: &str) -> String {
        debug!(target: LOG_DATE, "Starte Datumskonvertierung für: '{date}'");
        if date.is_empty() || len(date) != 6 || !date.chars().all(|c| c.is_ascii_digit()) {
            warn!(target: LOG_DATE, "Ungültiges Datumsformat: '{date}'");
            return String::new();
        }
        let (yy, mm, dd) = (&date[0..2], &date[2..4], &date[4..6]);
        debug!(target: LOG_DATE, "Extrahierte Komponenten - Jahr: {yy}, Monat: {mm}, Tag: {dd}");

        let month: u32 = mm.parse().unwrap_or(0);
        let day: u32 = dd.parse().unwrap_or(0);
        if !(1..=12).contains(&month) {
            error!(target: LOG_DATE, "Ungültiger Monat: {month}");
            return String::new();
        }
        const DAYS_IN_MONTH: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        if day < 1 || day > DAYS_IN_MONTH[(month - 1) as usize] {
            error!(target: LOG_DATE, "Tag {day} ist ungültig für Monat {month}");
            return String::new();
        }

        let formatted = format!("20{yy}-{mm}-{dd}");
        let year: i32 = 2000 + yy.parse::<i32>().unwrap_or(0);
        if NaiveDate::from_ymd_opt(year, month, day).is_some() {
            info!(target: LOG_DATE, "Datum erfolgreich konvertiert: '{formatted}'");
            formatted
        } else {
            error!(target: LOG_DATE, "Ungültiges Datum nach Formatierung: {formatted}");
            String::new()
        }
    }
}

/// Verarbeitung eines eingelesenen Barcodes.
#[derive(Debug, Default, Clone, Copy)]
pub struct BarcodeProcessor {
    pub gtin_validator: GtinValidator,
    pub date_converter: DateConverter,
}

impl BarcodeProcessor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Liest GTIN, Ablaufdatum und Seriennummer aus einem Barcode.
    pub fn process_barcode(&self, barcode: &str) -> Result<Decoded, BarcodeError> {
        info!(target: LOG_PROC, "Starte Barcode-Verarbeitung für: {barcode}");
        let result = self.process_inner(barcode);
        if let Err(e) = &result {
            error!(target: LOG_PROC, "Validierungsfehler beim Verarbeiten des Barcodes '{barcode}': {e}");
        }
        result
    }

    fn process_inner(&self, barcode: &str) -> Result<Decoded, BarcodeError> {
        Self::validate_barcode_input(barcode)?;
        let mut barcode = barcode.to_string();

        let (mut gtin, mut chk) = self.extract_and_validate_gtin(&barcode)?;
        if !chk {
            barcode = self.test_on_alternative_barcode(&barcode)?;
            (gtin, chk) = self.extract_and_validate_gtin(&barcode)?;
        }

        let djo = Self::check_djo_code(&barcode);
        let (expires, serial) = Self::extract_expiry_and_serial(&barcode, djo);
        let expires = if expires.is_empty() {
            String::new()
        } else {
            self.date_converter.convert_date(&expires)
        };

        info!(target: LOG_PROC, "Barcode erfolgreich verarbeitet - GTIN: {gtin}, Ablauf: {expires}, Serial: {serial}");
        Ok(Decoded {
            gtin,
            expires,
            serial,
            valid: chk,
        })
    }

    fn validate_barcode_input(barcode: &str) -> Result<(), BarcodeError> {
        if barcode.is_empty() {
            warn!(target: LOG_PROC, "Leerer Barcode übergeben");
            return Err(BarcodeError::Empty);
        }
        let n = len(barcode);
        if n < BARCODE_MIN_LENGTH {
            return Err(BarcodeError::TooShort(n));
        }
        Ok(())
    }

    fn extract_and_validate_gtin(&self, barcode: &str) -> Result<(String, bool), BarcodeError> {
        let gtin = slice(barcode, GTIN_START_POS, GTIN_END_POS);
        debug!(target: LOG_PROC, "GTIN extrahiert: {gtin}");
        let chk = self.gtin_validator.validate_gtin(&gtin)?;
        info!(target: LOG_PROC, "GTIN valid: {}", if chk { "True" } else { "False" });
        Ok((gtin, chk))
    }

    /// Manche Scanner liefern eine zusätzliche Stelle: zweites Zeichen weglassen und erneut prüfen.
    fn test_on_alternative_barcode(&self, barcode: &str) -> Result<String, BarcodeError> {
        info!(target: LOG_PROC, "Teste auf Fehler in Barcode");
        let alternative = format!("{}{}", slice(barcode, 0, 1), slice_from(barcode, 2));
        let (gtin, chk) = self.extract_and_validate_gtin(&alternative)?;
        if chk {
            info!(target: LOG_PROC, "alternativer Barcode-Test erfolgreich - GTIN: {gtin}");
            Ok(alternative)
        } else {
            Ok(barcode.to_string())
        }
    }

    fn check_djo_code(barcode: &str) -> bool {
        let djo_code = slice(barcode, DJO_CODE_START, DJO_CODE_END);
        let djo = djo_code == DJO_IDENTIFIER;
        debug!(target: LOG_PROC, "DJO-Code erkannt: {djo_code}, ist DJO: {djo}");
        djo
    }

    fn extract_expiry_and_serial(barcode: &str, djo: bool) -> (String, String) {
        let n = len(barcode);
        if !djo {
            let expires = if n > STANDARD_EXPIRE_END {
                slice(barcode, STANDARD_EXPIRE_START, STANDARD_EXPIRE_END)
            } else {
                String::new()
            };
            let serial = if n > STANDARD_SERIAL_START {
                slice_from(barcode, STANDARD_SERIAL_START)
            } else {
                String::new()
            };
            debug!(target: LOG_PROC, "Standard-Format: Ablauf={expires}, Serial={serial}");
            (expires, serial)
        } else {
            debug!(target: LOG_PROC, "DJO-Format erkannt, Barcode-Länge: {n}");
            let (expires, serial) = if n > DJO_EXPIRE_END_SHORT {
                (
                    slice(barcode, DJO_EXPIRE_START_LONG, DJO_EXPIRE_END_LONG),
                    slice(barcode, DJO_SERIAL_START_LONG, DJO_SERIAL_END_LONG),
                )
            } else {
                (
                    slice(barcode, DJO_EXPIRE_START_SHORT, DJO_EXPIRE_END_SHORT),
                    slice(barcode, DJO_SERIAL_START_LONG, DJO_SERIAL_END_SHORT),
                )
            };
            debug!(target: LOG_PROC, "DJO-Format: Ablauf={expires}, Serial={serial}");
            (expires, serial)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_barcode() {
        let d = BarcodeProcessor::new()
            .process_barcode("01040265752473701729113021240606/3768")
            .unwrap();
        assert_eq!(d.gtin, "04026575247370");
        assert_eq!(d.expires, "2029-11-30");
        assert_eq!(d.serial, "240606/3768");
        assert!(d.valid);
    }

    #[test]
    fn djo_barcodes() {
        let p = BarcodeProcessor::new();
        let d = p
            .process_barcode("010088891216695910112T1091A17260420")
            .unwrap();
        assert_eq!(
            (d.gtin.as_str(), d.expires.as_str(), d.serial.as_str()),
            ("00888912166959", "2026-04-20", "112T1091A")
        );
        let d = p
            .process_barcode("010088891216674410951R165517300116")
            .unwrap();
        assert_eq!(
            (d.gtin.as_str(), d.expires.as_str(), d.serial.as_str()),
            ("00888912166744", "2030-01-16", "951R1655")
        );
    }

    #[test]
    fn scanner_extra_digit_is_repaired() {
        let d = BarcodeProcessor::new()
            .process_barcode("0100805877684905917290731211024185/018")
            .unwrap();
        assert_eq!(d.gtin, "08058776849059");
        assert_eq!(d.expires, "2029-07-31");
        assert_eq!(d.serial, "1024185/018");
        assert!(d.valid);
    }

    #[test]
    fn too_short_and_empty() {
        let p = BarcodeProcessor::new();
        assert_eq!(p.process_barcode(""), Err(BarcodeError::Empty));
        assert_eq!(
            p.process_barcode("010402657524737"),
            Err(BarcodeError::TooShort(15))
        );
    }

    #[test]
    fn dates() {
        let c = DateConverter;
        assert_eq!(c.convert_date("280229"), "2028-02-29");
        assert_eq!(c.convert_date("290229"), "");
        assert_eq!(c.convert_date("291332"), "");
        assert_eq!(c.convert_date("2911"), "");
    }

    #[test]
    fn gtin13_check_digit() {
        assert_eq!(
            GtinValidator::calculate_gtin13_check_digit("400638133393"),
            1
        );
        assert!(GtinValidator.validate_gtin13("4006381333931"));
    }
}
