mod cert;
mod manifest;
mod toolchain;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::fs;
use std::path::Path;

#[derive(Parser)]
#[command(name = "rattle", version, about = "Unified CLI for Rattle for Everyone (RFE)")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new RFE package with rfe.json and standard directories
    Init { name: String },

    /// Verify the package and emit rfe.cert.json (no --unproved by default)
    Verify {
        #[arg(long, default_value = "HEAD")]
        commit: String,
        #[arg(long)]
        unproved: bool,
    },

    /// Pass arguments directly to the prebuilt rattle compiler binary
    Compile {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { name } => {
            let manifest = manifest::RfeManifest::default_for(&name);
            for dir in ["src", "specs", "proofs", "lemmas"] {
                fs::create_dir_all(dir)?;
            }
            manifest.save(Path::new("rfe.json"))?;
            println!("Initialized RFE package '{name}' with rfe.json");
        }
        Commands::Verify { commit, unproved } => {
            if unproved {
                eprintln!("WARNING: --unproved enabled; certificate is NOT valid for publishing.");
            }
            let manifest = manifest::RfeManifest::load(Path::new("rfe.json"))?;
            let compiler_bin = toolchain::find_compiler_bin()?;
            let compiler_sha = cert::sha256_file(&compiler_bin)?;

            // Placeholder hashes until tarball + spec/proof tree hashing are wired up
            let cert_data = cert::RfeCertificate {
                package: manifest.name,
                version: manifest.version,
                commit_sha: commit,
                tarball_sha256: String::new(),
                rfe_compiler_sha256: compiler_sha,
                specs_sha256: String::new(),
                proofs_sha256: String::new(),
                obligations_checked: 0,
                unproved_modules: Vec::new(),
                signature_ed25519: None,
            };
            cert::write_certificate(Path::new("rfe.cert.json"), &cert_data)?;
            println!("Wrote rfe.cert.json using compiler {}", cert_data.rfe_compiler_sha256);
        }
        Commands::Compile { args } => {
            let compiler_bin = toolchain::find_compiler_bin()?;
            toolchain::run_compiler(&compiler_bin, &args)?;
        }
    }

    Ok(())
}
