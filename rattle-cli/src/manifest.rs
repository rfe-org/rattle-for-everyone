use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Deserialize)]
pub struct RfeManifest {
    pub name: String,
    pub version: String,
    pub entry: String,
    pub layout: Layout,
    pub toolchain: Toolchain,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    pub repository: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Layout {
    pub src: String,
    pub specs: String,
    pub proofs: String,
    pub lemmas: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Toolchain {
    pub compiler: String,
    pub min_version: String,
}

impl RfeManifest {
    pub fn default_for(name: &str) -> Self {
        Self {
            name: name.to_string(),
            version: "0.1.0".to_string(),
            entry: "src/main.rt".to_string(),
            layout: Layout {
                src: "src".to_string(),
                specs: "specs".to_string(),
                proofs: "proofs".to_string(),
                lemmas: "lemmas".to_string(),
            },
            toolchain: Toolchain {
                compiler: "rattle".to_string(),
                min_version: "0.1.0".to_string(),
            },
            dependencies: BTreeMap::new(),
            repository: None,
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read manifest at {}", path.display()))?;
        serde_json::from_str(&content).context("Invalid rfe.json format")
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)
            .with_context(|| format!("Failed to write manifest at {}", path.display()))
    }
}
