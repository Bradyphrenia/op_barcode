//! Protokoll wie im Python-Programm:
//! `Zeit - Bereich - Stufe - Meldung` auf der Konsole und in einer Datei.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

use log::{Level, LevelFilter, Log, Metadata, Record};

pub const LOG_FILE: &str = "barcode_processor.log";

/// Bereiche, die dieses Programm protokolliert (Meldungen der Fenster-Bibliothek bleiben draußen).
const OWN_TARGETS: &[&str] = &[
    "MainWindow",
    "BarcodeProcessor",
    "GtinValidator",
    "DateConverter",
    "FileOpenDialog",
    "data.import_ep",
    "root",
];

struct Logger {
    file: Mutex<Option<File>>,
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Info && OWN_TARGETS.contains(&metadata.target())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            Level::Error => "ERROR",
            Level::Warn => "WARNING",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        };
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S,%3f");
        let line = format!(
            "{now} - {} - {level} - {}\n",
            record.target(),
            record.args()
        );
        print!("{line}");
        if let Ok(mut guard) = self.file.lock()
            && let Some(f) = guard.as_mut()
        {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut guard) = self.file.lock()
            && let Some(f) = guard.as_mut()
        {
            let _ = f.flush();
        }
    }
}

/// Startet das Protokoll (Konsole und Datei `file_name`).
pub fn init(file_name: impl AsRef<std::path::Path>) {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_name)
        .ok();
    let logger = Logger {
        file: Mutex::new(file),
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
}
