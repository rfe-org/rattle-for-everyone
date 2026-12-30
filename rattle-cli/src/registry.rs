use crate::cert;
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;

#[derive(Debug, Deserialize)]
pub struct RegistryConfig {
    pub registry: String,
    pub index_path: String,
    pub cert_path: String,
    pub pub_key: String,
}

#[derive(Debug, Deserialize)]
pub struct PackageIndex {
    pub name: String,
    pub versions: Vec<PackageVersion>,
}

#[derive(Debug, Deserialize)]
pub struct PackageVersion {
    pub version: String,
    pub tarball_url: String,
    pub tarball_sha256: String,
    pub cert_url: String,
    pub rfe_compiler_sha256: String,
    #[serde(default)]
    pub deps: Vec<String>,
}

fn fetch_text(url: &str) -> Result<String> {
    ureq::get(url)
        .call()
        .with_context(|| format!("HTTP GET failed for {url}"))?
        .body_mut()
        .read_to_string()
        .with_context(|| format!("Failed to read response body from {url}"))
}

fn fetch_bytes(url: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    ureq::get(url)
        .call()
        .with_context(|| format!("HTTP GET failed for {url}"))?
        .body_mut()
        .as_reader()
        .read_to_end(&mut bytes)
        .with_context(|| format!("Failed to read binary body from {url}"))?;
    Ok(bytes)
}

fn join_url(base: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        path.to_string()
    } else {
        format!(
            "{}/{}",
            base.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    }
}

pub fn install_package(registry_url: &str, name: &str, version: Option<&str>) -> Result<PathBuf> {
    // 1. Fetch registry config
    let config_url = join_url(registry_url, "config.json");
    let config: RegistryConfig = serde_json::from_str(&fetch_text(&config_url)?)
        .context("Failed to parse config.json")?;

    // 2. Fetch package index
    let index_rel = config.index_path.replace("{name}", name);
    let index_url = join_url(&config.registry, &index_rel);
    let index: PackageIndex = serde_json::from_str(&fetch_text(&index_url)?)
        .with_context(|| format!("Failed to parse index for '{name}'"))?;

    // 3. Pick requested version (or latest)
    let entry = match version {
        Some(v) => index
            .versions
            .iter()
            .find(|e| e.version == v)
            .with_context(|| format!("Version '{v}' not found for package '{name}'"))?,
        None => index
            .versions
            .last()
            .with_context(|| format!("No versions published for package '{name}'"))?,
    };

    // 4. Download & verify Ed25519 certificate locally
    let cert_url = join_url(&config.registry, &entry.cert_url);
    let cert_json = fetch_text(&cert_url)?;
    let parsed_cert: cert::RfeCertificate =
        serde_json::from_str(&cert_json).context("Failed to parse package certificate")?;

    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let cache_root = PathBuf::from(home).join(".cache/rattle");
    fs::create_dir_all(&cache_root)?;

    let tmp_pub = cache_root.join("registry_pub.tmp");
    fs::write(&tmp_pub, config.pub_key.trim())?;
    let verify_res = cert::verify_certificate(&parsed_cert, &tmp_pub);
    let _ = fs::remove_file(&tmp_pub);
    verify_res.with_context(|| {
        format!(
            "Certificate verification failed for {}@{}",
            name, entry.version
        )
    })?;

    // 5. Download tarball & verify SHA-256
    let tarball_bytes = fetch_bytes(&entry.tarball_url)?;
    let tmp_tarball = cache_root.join(format!("{}-{}.tar.gz", name, entry.version));
    fs::write(&tmp_tarball, &tarball_bytes)?;

    let actual_sha = cert::sha256_file(&tmp_tarball)?;
    let expected_sha = entry
        .tarball_sha256
        .strip_prefix("sha256:")
        .unwrap_or(&entry.tarball_sha256);

    if actual_sha != expected_sha {
        let _ = fs::remove_file(&tmp_tarball);
        bail!(
            "SHA-256 mismatch for {}@{}:\n  expected: {}\n  actual:   {}",
            name,
            entry.version,
            expected_sha,
            actual_sha
        );
    }

    // 6. Unpack into ~/.cache/rattle/packages/<name>-<version>/
    let dest = cache_root
        .join("packages")
        .join(format!("{}-{}", name, entry.version));
    if dest.exists() {
        fs::remove_dir_all(&dest)?;
    }
    fs::create_dir_all(&dest)?;

    let tar_gz = File::open(&tmp_tarball)?;
    let decoder = flate2::read::GzDecoder::new(tar_gz);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(&dest)
        .with_context(|| format!("Failed to unpack tarball into {}", dest.display()))?;
    let _ = fs::remove_file(&tmp_tarball);

    Ok(dest)
}

pub fn generate_registration(
    name: &str,
    version: &str,
    tarball_url: &str,
    tarball_path: &std::path::Path,
    cert_path: &std::path::Path,
) -> Result<String> {
    let cert_json = fs::read_to_string(cert_path)
        .with_context(|| format!("Failed to read certificate at {}", cert_path.display()))?;
    let parsed_cert: cert::RfeCertificate =
        serde_json::from_str(&cert_json).context("Invalid rfe.cert.json")?;

    let tarball_sha = cert::sha256_file(tarball_path)?;
    let entry = serde_json::json!({
        "name": name,
        "versions": [
            {
                "version": version,
                "tarball_url": tarball_url,
                "tarball_sha256": format!("sha256:{tarball_sha}"),
                "cert_url": format!("/certs/{name}/{version}.cert.json"),
                "rfe_compiler_sha256": parsed_cert.rfe_compiler_sha256,
                "deps": []
            }
        ]
    });

    let index_str = serde_json::to_string_pretty(&entry)?;
    let out_dir = PathBuf::from("rfe-submission");
    fs::create_dir_all(out_dir.join("index"))?;
    fs::create_dir_all(out_dir.join(format!("certs/{name}")))?;

    fs::write(out_dir.join(format!("index/{name}.json")), &index_str)?;
    fs::write(
        out_dir.join(format!("certs/{name}/{version}.cert.json")),
        &cert_json,
    )?;

    Ok(format!(
        "Generated PR bundle in ./rfe-submission/:\n  - index/{name}.json\n  - certs/{name}/{version}.cert.json\n\nNext: Copy those two files into a fork of rfe-index and open a Pull Request."
    ))
}
