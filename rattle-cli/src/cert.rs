use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::Rng;

#[derive(Clone, Debug, Serialize, Deserialize)]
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

pub fn git_commit_sha() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn sha256_dir(dir: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};

    let mut files = Vec::new();
    fn collect(root: &Path, current: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<()> {
        if !current.is_dir() {
            return Ok(());
        }
        for entry in fs::read_dir(current)? {
            let path = entry?.path();
            if path.is_dir() {
                collect(root, &path, out)?;
            } else if path.is_file() {
                out.push(path);
            }
        }
        Ok(())
    }
    collect(dir, dir, &mut files)?;
    files.sort();

    let mut hasher = Sha256::new();
    for path in files {
        let rel = path.strip_prefix(dir).unwrap_or(&path);
        hasher.update(rel.to_string_lossy().as_bytes());
        hasher.update(b"\0");
        hasher.update(fs::read(&path)?);
        hasher.update(b"\0");
    }
    Ok(format!("{:x}", hasher.finalize()))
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

/// Generates a new Ed25519 keypair and saves both as Base64 files.
/// Keep `priv_path` outside any public repo (e.g. ~/.config/rattle/signing.key).
pub fn generate_keypair(priv_path: &Path, pub_path: &Path) -> Result<()> {
    let mut secret = [0u8; 32];
    rand::rng().fill_bytes(&mut secret);
    let signing_key = SigningKey::from_bytes(&secret);
    let verifying_key = signing_key.verifying_key();

    if let Some(parent) = priv_path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Some(parent) = pub_path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(priv_path, BASE64.encode(signing_key.to_bytes()))
        .with_context(|| format!("Failed to write private key to {}", priv_path.display()))?;
    fs::write(pub_path, BASE64.encode(verifying_key.to_bytes()))
        .with_context(|| format!("Failed to write public key to {}", pub_path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(priv_path, fs::Permissions::from_mode(0o600))?;
    }

    Ok(())
}

/// Serializes the certificate with `signature_ed25519` cleared so signing
/// and verification operate on the exact same byte sequence.
fn signing_payload(cert: &RfeCertificate) -> Result<Vec<u8>> {
    let mut clone = cert.clone();
    clone.signature_ed25519 = None;
    serde_json::to_vec(&clone).context("Failed to serialize certificate payload")
}

/// Signs `cert` using the Base64-encoded Ed25519 private key at `priv_key_path`.
pub fn sign_certificate(cert: &mut RfeCertificate, priv_key_path: &Path) -> Result<()> {
    let raw = fs::read_to_string(priv_key_path)
        .with_context(|| format!("Failed to read private key at {}", priv_key_path.display()))?;
    let bytes: [u8; 32] = BASE64
        .decode(raw.trim())
        .context("Private key is not valid Base64")?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Private key must be 32 bytes"))?;

    let signing_key = SigningKey::from_bytes(&bytes);
    let payload = signing_payload(cert)?;
    let sig: Signature = signing_key.sign(&payload);
    cert.signature_ed25519 = Some(BASE64.encode(sig.to_bytes()));
    Ok(())
}

/// Verifies `cert`'s Ed25519 signature against the Base64-encoded public key at `pub_key_path`.
pub fn verify_certificate(cert: &RfeCertificate, pub_key_path: &Path) -> Result<()> {
    let sig_b64 = cert
        .signature_ed25519
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("Certificate has no signature_ed25519 field"))?;

    let raw_pub = fs::read_to_string(pub_key_path)
        .with_context(|| format!("Failed to read public key at {}", pub_key_path.display()))?;
    let pub_bytes: [u8; 32] = BASE64
        .decode(raw_pub.trim())
        .context("Public key is not valid Base64")?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Public key must be 32 bytes"))?;
    let verifying_key = VerifyingKey::from_bytes(&pub_bytes)
        .context("Invalid Ed25519 public key")?;

    let sig_bytes: [u8; 64] = BASE64
        .decode(sig_b64.trim())
        .context("Signature is not valid Base64")?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Signature must be 64 bytes"))?;
    let signature = Signature::from_bytes(&sig_bytes);

    let payload = signing_payload(cert)?;
    verifying_key
        .verify(&payload, &signature)
        .map_err(|_| anyhow::anyhow!("Ed25519 signature verification failed"))?;

    Ok(())
}
