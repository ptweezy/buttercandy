//! The measures' scores as rows of a table, to hold one build's against
//! another's. Where `BUTTERCANDY_SCORES` names a file, a measure appends a
//! row to it for each score it keeps: the measure, the set of music, the
//! half of it (`chosen`, or `held` with `BUTTERCANDY_HELD`), the condition
//! it was heard through (`clean`, or as `BUTTERCANDY_CAPTURE` names it),
//! the score's name and its value, tab-separated. What a measure prints is
//! the same either way.

use std::io::Write;

/// Keeps the score `name` of `set` that `test` measured, as a row of the
/// table `BUTTERCANDY_SCORES` names (if it names one). The value is kept
/// whole, not rounded as it is printed.
pub fn row(test: &str, set: &str, name: &str, value: f64) {
    // (First of all: a score is refused where a condition is named and
    // nothing was heard through it.)
    let condition = super::capture::heard_as();
    let Some(path) = std::env::var_os("BUTTERCANDY_SCORES") else {
        return;
    };
    let half = if std::env::var_os("BUTTERCANDY_HELD").is_some() {
        "held"
    } else {
        "chosen"
    };
    let line = format!("{test}\t{set}\t{half}\t{condition}\t{name}\t{value}\n");
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .unwrap_or_else(|e| panic!("{}: {e}", std::path::Path::new(&path).display()));
}
