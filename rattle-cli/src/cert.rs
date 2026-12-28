use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
pub struct RfeCertificate {
    pub package: String,
    pub version: String,
    pub commit_sha: String,
    pub tarball_sha256: String,
    pub rfe_compiler_sha256: String,
    pub specs_sha256: String,
    pub proofs_sha256: String,
    pub obligations_checked: u64,
    pub unproved_modules: Vec<String>,
    pub signature_ed25519: Option<String>,
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let bytes = fs::read(path)
        .with_context(|| format!("Failed to read file for hashing: {}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(hex::encode(hasher.finalize()))
}

pub fn write_certificate(path: &Path, cert: &RfeCertificate) -> Result<()> {
    let json = serde_json::to_string_pretty(cert)?;
    fs::write(path, json)
        .with_context(|| format!("Failed to write certificate to {}", path.display()))
}
