//! The measures' scores as rows of a table, to hold one build's against
//! another's. Where `BUTTERCANDY_SCORES` names a file, a measure appends a
//! row to it for each score it keeps: the measure, the set of music, the
//! half of it (`chosen`, or `held` with `BUTTERCANDY_HELD`), the condition
//! it was measured under, the score's name and its value, tab-separated.
//! What a measure prints is the same either way.
//!
//! The condition is `clean`, or as `BUTTERCANDY_CAPTURE` names what the
//! music was heard through; and after it, after commas, every other switch
//! that is set: `living,mind=ear`. For a switch may change what is heard,
//! or what is scored of it, and the row would else pass for one without.

use std::io::Write;

/// The switches (but for `BUTTERCANDY_`) that a row's condition leaves
/// out: what it has already (`CAPTURE` before the rest, `HELD` as the
/// half), and those that change no score: where rows are kept, and what
/// was heard, what was told of it and each song told, whether each piece is
/// printed too, and how many are heard at once.
const LEFT_OUT: [&str; 9] = [
    "CAPTURE",
    "HELD",
    "SCORES",
    "CACHE",
    "CAPTURE_CACHE",
    "TELLINGS",
    "TELLS",
    "EACH",
    "AT_ONCE",
];

/// And those that a set of the band's says itself (`band@144,mind=ear`:
/// see `band_set` in judge.rs).
const BY_THE_BAND: [&str; 5] = ["FPS", "RATE", "MIND", "REACT", "SONGS"];

/// The condition a row of `set` is kept under, where the environment is
/// `vars` (each a name and its value).
fn condition(set: &str, vars: impl Iterator<Item = (String, String)>) -> String {
    let mut heard = "clean".to_owned();
    let mut switches = Vec::new();
    for (name, value) in vars {
        let Some(name) = name.strip_prefix("BUTTERCANDY_") else {
            continue;
        };
        // (A row is one line, and its values stand between tabs.)
        let value = value.replace(['\t', '\n', '\r'], " ");
        if name == "CAPTURE" {
            heard.clone_from(&value);
        }
        let said = LEFT_OUT.contains(&name) || (set.starts_with("band@") && BY_THE_BAND.contains(&name));
        if !said {
            switches.push(format!(",{}={value}", name.to_lowercase()));
        }
    }
    switches.sort();
    heard + &switches.concat()
}

/// Keeps the score `name` of `set` that `test` measured, as a row of the
/// table `BUTTERCANDY_SCORES` names (if it names one). The value is kept
/// whole, not rounded as it is printed.
pub fn row(test: &str, set: &str, name: &str, value: f64) {
    super::capture::refuse_unheard();
    let Some(path) = std::env::var_os("BUTTERCANDY_SCORES") else {
        return;
    };
    let half = if std::env::var_os("BUTTERCANDY_HELD").is_some() {
        "held"
    } else {
        "chosen"
    };
    let lossy = |text: std::ffi::OsString| text.to_string_lossy().into_owned();
    let condition = condition(
        set,
        std::env::vars_os().map(|(name, value)| (lossy(name), lossy(value))),
    );
    let line = format!("{test}\t{set}\t{half}\t{condition}\t{name}\t{value}\n");
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| file.write_all(line.as_bytes()))
        .unwrap_or_else(|e| panic!("{}: {e}", std::path::Path::new(&path).display()));
}

/// A row says under what it was measured, and says it once; and one that
/// was measured with no switch set keeps the name such rows have had.
#[test]
fn a_row_says_which_switches_were_set() {
    let of = |set: &str, vars: &[(&str, &str)]| {
        let named = vars.iter().map(|&(name, value)| (name.to_owned(), value.to_owned()));
        condition(set, named)
    };
    // As the measures are run to be held against their base.
    let plain = [
        ("PATH", "/usr/bin"),
        ("X", "0"),
        ("BUTTERCANDY_SCORES", "scores.tsv"),
        ("BUTTERCANDY_CACHE", "_cache"),
        ("BUTTERCANDY_HELD", "1"),
        ("BUTTERCANDY_EACH", "1"),
    ];
    assert_eq!(of("ballroom", &plain), "clean");
    let faster = [("BUTTERCANDY_FPS", "144"), ("BUTTERCANDY_MIND", "ear")];
    assert_eq!(of("band@144,mind=ear/pop", &faster), "clean");
    // Through a microphone, as `capture_all` runs them.
    let living = [
        ("BUTTERCANDY_MIND", "ear"),
        ("BUTTERCANDY_AT_ONCE", "5"),
        ("BUTTERCANDY_CAPTURE", "living"),
        ("BUTTERCANDY_CAPTURE_CACHE", "1"),
    ];
    assert_eq!(of("band@60,mind=ear", &living), "living");
    assert_eq!(of("idmt", &living), "living,mind=ear");
    // Whatever order they are set in, and whatever they say.
    let mut both = [
        ("BUTTERCANDY_SILENCE_RESTART", "0"),
        ("BUTTERCANDY_CHORDS_AFRESH", "1"),
        ("BUTTERCANDY_NET", "a\tb"),
    ];
    let says = "clean,chords_afresh=1,net=a b,silence_restart=0";
    assert_eq!(of("rwc-p", &both), says);
    both.reverse();
    assert_eq!(of("rwc-p", &both), says);
}
