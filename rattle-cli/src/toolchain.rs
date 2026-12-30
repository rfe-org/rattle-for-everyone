use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use flate2::read::GzDecoder;
use tar::Archive;

/// Embedded logic manifest (42 libraries: 37 stated_logic + 5 extra).
pub const LOGIC_HASHES_BYTES: &[u8] = include_bytes!("../assets/logic-hashes.txt");

/// Embedded tarball of clean `.antt`-only library folders.
pub const LOGIC_TAR_GZ: &[u8] = include_bytes!("../assets/logic.tar.gz");

pub struct LogicBundle {
    pub hashes_path: PathBuf,
    pub logic_dir: PathBuf,
    pub libraries: Vec<String>,
}

/// Ensures the embedded logic libraries and hash file are extracted under
/// `<cache_root>/logic/` and returns their paths and library names.
pub fn ensure_logic_bundle(cache_root: &Path) -> io::Result<LogicBundle> {
    let logic_base = cache_root.join("logic");
    let hashes_path = logic_base.join("logic-hashes.txt");
    let logic_dir = logic_base.join("libs");
    let stamp_path = logic_base.join(".version");

    let manifest = std::str::from_utf8(LOGIC_HASHES_BYTES).map_err(|e| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("logic-hashes.txt is not valid UTF-8: {e}"),
        )
    })?;

    let libraries = parse_library_names(manifest);
    if libraries.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "embedded logic-hashes.txt contained no library entries",
        ));
    }

    let needs_extract = match fs::read(&stamp_path) {
        Ok(existing) => {
            existing != LOGIC_HASHES_BYTES || !logic_dir.is_dir() || !hashes_path.is_file()
        }
        Err(_) => true,
    };

    if needs_extract {
        if logic_dir.exists() {
            fs::remove_dir_all(&logic_dir)?;
        }
        fs::create_dir_all(&logic_dir)?;

        let decoder = GzDecoder::new(LOGIC_TAR_GZ);
        let mut archive = Archive::new(decoder);
        archive.unpack(&logic_dir)?;

        fs::write(&hashes_path, LOGIC_HASHES_BYTES)?;
        fs::write(&stamp_path, LOGIC_HASHES_BYTES)?;
    }

    Ok(LogicBundle {
        hashes_path,
        logic_dir,
        libraries,
    })
}

fn parse_library_names(manifest: &str) -> Vec<String> {
    manifest
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| line.split_whitespace().next().map(ToOwned::to_owned))
        .collect()
}

/// Invokes the compiler binary with the given arguments.
pub fn run_compiler(compiler_bin: &Path, args: &[String]) -> Result<()> {
    let status = Command::new(compiler_bin)
        .args(args)
        .status()
        .with_context(|| format!("Failed to spawn compiler at {}", compiler_bin.display()))?;

    if !status.success() {
        bail!("Compiler exited with status: {status}");
    }
    Ok(())
}

pub fn find_compiler_bin() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("RATTLE_COMPILER_BIN") {
        let p = PathBuf::from(custom);
        if p.exists() {
            return Ok(p);
        }
        bail!("RATTLE_COMPILER_BIN points to missing file: {}", p.display());
    }

    if let Ok(home) = std::env::var("HOME") {
        let cached = PathBuf::from(home).join(".cache/rattle/rattle");
        if cached.exists() {
            return Ok(cached);
        }
    }

    let local = PathBuf::from("/home/moses/projects/rattle-for-everyone/rattle/build/rattle");
    if local.exists() {
        return Ok(local);
    }

    bail!("Could not find rattle compiler binary. Set RATTLE_COMPILER_BIN or place it at ~/.cache/rattle/rattle")
}
