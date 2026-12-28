use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Verified prebuilt compiler binary embedded directly into the standalone `rattle` CLI.
const EMBEDDED_COMPILER: &[u8] = include_bytes!("../assets/rattle-compiler");
const EXPECTED_SHA256: &str = "f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0";

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Locate the compiler binary, extracting and verifying the embedded copy on first run.
/// Honors `RATTLE_COMPILER_BIN` if explicitly set for development overrides.
pub fn find_compiler_bin() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("RATTLE_COMPILER_BIN") {
        let p = PathBuf::from(custom);
        if p.exists() {
            return Ok(p);
        }
        bail!("RATTLE_COMPILER_BIN points to missing file: {}", p.display());
    }

    ensure_embedded_compiler()
}

pub fn ensure_embedded_compiler() -> Result<PathBuf> {
    let cache_dir = dirs::cache_dir()
        .context("Could not determine user cache directory (set XDG_CACHE_HOME or HOME)")?
        .join("rattle")
        .join(EXPECTED_SHA256);

    let bin_path = cache_dir.join("rattle-compiler");

    if bin_path.exists() {
        let existing = fs::read(&bin_path)
            .with_context(|| format!("Failed to read cached compiler at {}", bin_path.display()))?;
        if sha256_bytes(&existing) == EXPECTED_SHA256 {
            return Ok(bin_path);
        }
        eprintln!("Cached compiler checksum mismatch; re-extracting verified binary...");
    }

    let actual = sha256_bytes(EMBEDDED_COMPILER);
    if actual != EXPECTED_SHA256 {
        bail!(
            "Embedded compiler SHA-256 mismatch: expected {EXPECTED_SHA256}, got {actual}"
        );
    }

    fs::create_dir_all(&cache_dir)
        .with_context(|| format!("Failed to create cache dir {}", cache_dir.display()))?;

    fs::write(&bin_path, EMBEDDED_COMPILER)
        .with_context(|| format!("Failed to extract compiler to {}", bin_path.display()))?;

    let mut perms = fs::metadata(&bin_path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&bin_path, perms)
        .with_context(|| format!("Failed to mark {} executable", bin_path.display()))?;

    Ok(bin_path)
}

pub fn run_compiler(bin: &Path, args: &[String]) -> Result<()> {
    let status = Command::new(bin)
        .args(args)
        .status()
        .with_context(|| format!("Failed to invoke compiler at {}", bin.display()))?;

    if !status.success() {
        bail!("Compiler exited with status: {}", status);
    }
    Ok(())
}
