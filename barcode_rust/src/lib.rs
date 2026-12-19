//! Barcode-Leser – Rust-Version des PyQt5-Programms `op_barcode`.
//!
//! * [`barcode`]  – Auswertung der Barcodes (entspricht `mainwindow/m_window.py`)
//! * [`search`]   – Suche GTIN ⇄ Referenznummer in der json-Datei (entspricht `data/import_ep.py`)
//! * [`config`]   – die Datei `json_file.cfg` mit dem Pfad zur json-Datei
//! * [`logging`]  – Protokoll auf der Konsole und in `barcode_processor.log`

pub mod barcode;
pub mod config;
pub mod logging;
pub mod pystr;
pub mod search;
