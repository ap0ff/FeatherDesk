//! WPMAGIC stub exe builder.
//!
//! Usage: `builder <input-video> <output.exe> [mute]`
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
//! `flags` bit 0 means "mute audio". This legacy single-file format currently
//! packages silent video; the optional `mute` argument is kept for CLI clarity.

use std::{env, fs, io, io::Write, path::Path};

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
    if args.len() < 3 || args.len() > 4 {
        eprintln!("usage: builder <input-video> <output.exe> [mute]");
        eprintln!("  <input-video> : video file to embed");
        eprintln!("  <output.exe>  : final player exe (stub + video + footer)");
        eprintln!("  [mute]        : package with audio muted (default)");
        std::process::exit(2);
    }

    if let Err(error) = build(&args[1], &args[2], args.get(3).map(String::as_str)) {
        eprintln!("builder: {error}");
        std::process::exit(1);
    }
}

fn build(input: &str, output: &str, audio_mode: Option<&str>) -> io::Result<()> {
    match audio_mode.unwrap_or("mute") {
        "mute" => {}
        other => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown audio mode '{other}'; use mute"),
            ))
        }
    };
    let input_path = Path::new(input).canonicalize()?;
    let output_path = Path::new(output);
    if output_path.exists() && output_path.canonicalize()? == input_path {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input and output paths must be different",
        ));
    }
    let stub_path = stub_path();
    let stub_canonical = stub_path.canonicalize()?;
    if output_path.exists() && output_path.canonicalize()? == stub_canonical {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "output cannot overwrite the player stub",
        ));
    }
    let video_len = fs::metadata(&input_path)?.len();
    if video_len == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "input video is empty",
        ));
    }

    fs::copy(&stub_path, output_path)?;
    let mut out = fs::OpenOptions::new().append(true).open(output_path)?;
    let mut video = fs::File::open(&input_path)?;
    let copied = io::copy(&mut video, &mut out)?;
    if copied != video_len {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "video changed while it was being packaged",
        ));
    }
    out.write_all(&video_len.to_le_bytes())?;
    out.write_all(&[1])?;
    out.write_all(b"WPMAGIC!")?;
    out.flush()?;

    println!(
        "built {} -> {} (video {} bytes, muted)",
        input_path.display(),
        output_path.display(),
        video_len
    );
    Ok(())
}
