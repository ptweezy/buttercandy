//! Link settings the code cannot carry itself.

fn main() {
    // buttercandy runs on macOS 11 and later, but capturing system audio
    // goes through Core Audio's process taps, which arrived in macOS 14.2.
    // Linked as usual, the program would not even start on an older macOS,
    // for want of those functions. Linked weakly, a missing function is
    // null instead, and src/support.rs keeps buttercandy from calling it.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo::rustc-link-arg=-Wl,-weak_framework,CoreAudio");
    }
    println!("cargo::rerun-if-changed=build.rs");
}
