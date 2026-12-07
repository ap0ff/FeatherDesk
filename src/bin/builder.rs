//! WPMAGIC stub exe builder.
//!
//! Usage: `builder <input.mp4> <output.exe> [mute|sound]`
//!
//! Copies the player stub (`target/release/wpmagic.exe`), appends the raw
//! video bytes and writes the 17-byte footer:
//!
//! ```text
//! +----------------+--------------------+--------+------------+
//! | ...player data | u64 LE video size  | flags  | "WPMAGIC!" |
//! +----------------+--------------------+--------+------------+
//! ```
//!
//! `flags` bit 0 means "mute audio". The player binary later reads its own
//! exe, finds the footer and plays the appended video.

use std::env;

/// The compiled player stub that gets embedded. Kept next to the cargo build
/// output so the builder can always package a fresh player binary.
fn stub_path() -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    for name in ["wpmagic.exe", "WPMAGIC.exe"] {
        let p = dir.join(name);
        if p.is_file() {
            return p;
        }
    }
    dir.join("wpmagic.exe")
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: builder <input-video> <output.exe> [mute|sound]");
        eprintln!("  <input-video> : video file to embed");
        eprintln!("  <output.exe>  : final player exe (stub + video + footer)");
        eprintln!("  [mute|sound]  : start muted (default) or with sound");
        std::process::exit(2);
    }

    let input = &args[1];
    let has_sound = args.get(3).map(|s| s == "sound").unwrap_or(false);
    let stem = std::path::Path::new(input)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "video".to_string());
    let output = format!("{}_wallpaper.exe", stem);

    let mp4 = std::fs::read(input).expect("failed to read input video");
    let stub = std::fs::read(stub_path()).expect("failed to read player stub exe");

    let mut out = stub;
    out.extend_from_slice(&mp4);
    out.extend_from_slice(&(mp4.len() as u64).to_le_bytes());
    out.push(if has_sound { 0 } else { 1 });
    out.extend_from_slice(b"WPMAGIC!");

    std::fs::write(&output, out).expect("failed to write output exe");

    println!(
        "built {} -> {} (video {} bytes, sound={})",
        input,
        output,
        mp4.len(),
        has_sound
    );
}
