# Barcode-Leser (Rust)

Der Barcode-Leser läuft eigenständig ohne Python. Auf dem Mac öffnest du **Barcode-Leser.app** per Doppelklick direkt in diesem Projektordner.

1. Prüfe unten im Fenster, ob die Artikel geladen sind. Falls nötig, öffne **Datei → json-Datei auswählen**, wähle deine Artikeldatei und bestätige mit **Auswählen**.
2. Wähle **Ref-Nummer** oder **GTIN** für die automatische Kopie in die Zwischenablage.
3. Scanne den Barcode oder gib ihn ein und klicke auf **Lesen**. Das Eingabefeld ist danach wieder für den nächsten Scan bereit.
4. Für die umgekehrte Suche gib die Ref-Nummer ein und klicke auf **<<**. Wähle zuvor **GTIN**, wenn du das Ergebnis kopieren möchtest.

## Mac-App neu erstellen

Im Rust-Projektordner erstellt `./build-macos.sh` das App-Paket mit Symbol und lokaler Signatur.

## Bauen und starten

```bash
cd barcode_rust
cargo build --release
cargo run --release          # startet das Fenster
```

Das fertige Programm liegt danach in `target/release/barcode` (Windows: `barcode.exe`).

## Programmsymbol

Das Symbol (blaue Kachel mit Barcode, rotem Scan-Strich und grünem Häkchen) liegt in `assets/`:

* `assets/icon.png` – wird beim Start als Fenster-Symbol gesetzt (unter macOS auch im Dock,
  unter Windows in Titelleiste und Taskleiste).
* `assets/icon.ico` – wird beim Bauen für Windows über `build.rs` in `barcode.exe` eingebettet,
  damit der Explorer das Symbol zeigt.

Neu zeichnen (z. B. nach Änderung der Farben in `examples/make_icon.rs`):

```bash
cargo run --release --example make_icon
```

## Konfiguration

Die Rust-Version hat eine eigene `json_file.cfg` im Rust-Projektordner. Sie enthält den Pfad zur Artikeldatei. Das Protokoll `barcode_processor.log` liegt daneben. Lass das App-Paket in diesem Ordner, damit es die Einstellungen beim Doppelklick findet.

## Aufbau

| Datei              | entspricht im Python-Programm                          |
|--------------------|--------------------------------------------------------|
| `src/main.rs`      | `barcode.py`, `mainwindow/`, `find_json_file/`, `info/`|
| `src/barcode.rs`   | `GtinValidator`, `DateConverter`, `BarcodeProcessor`   |
| `src/search.rs`    | `data/import_ep.py` (Suche GTIN ⇄ Ref-Nummer)          |
| `src/config.rs`    | Lesen/Schreiben von `json_file.cfg`                    |
| `src/logging.rs`   | `logging.basicConfig(...)`                             |

## Tests

```bash
cargo test --release
```

Die Tests vergleichen mit Ergebnissen, die mit dem Python-Code erzeugt wurden (`tests/fixtures`):
22 Barcodes (auch DJO, fehlerhafte Scans, ungültige Daten) und 895 Suchen GTIN ⇄ Ref-Nummer in
der konfigurierten Artikeldatei (alternativer Pfad über die Umgebungsvariable `EP_ARTIKEL_JSON`,
fehlt die Datei, wird dieser Test übersprungen). Auch wenn eine Nummer in mehreren Artikeln vorkommt,
liefert die Rust-Version denselben Artikel wie Python.

## Unterschiede zum Original

* Die Fenster-Bibliothek ist egui statt Qt; das Menü sitzt im Fenster statt in der macOS-Menüleiste.
* Die Statuszeile zeigt, wie viele Artikel geladen sind (im Original leer).
* Fehlt `json_file.cfg`, startet das Programm trotzdem (ohne Artikeldaten) statt abzubrechen.
* Das Protokoll landet in `barcode_processor.log`; im Python-Programm ging es wegen der Lade-Reihenfolge
  der Module tatsächlich in `import_ep.log`.
* Der Info-Text sagt „in Rust entwickelt“ statt „mit PyQt5 entwickelt“.
