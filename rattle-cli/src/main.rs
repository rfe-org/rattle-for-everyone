mod cert;
mod manifest;
mod registry;
mod toolchain;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::fs;
use std::path::Path;
use std::path::PathBuf;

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

    /// Verify the package and emit rfe.cert.json (strict by default)
    Verify {
        #[arg(long, default_value = "HEAD")]
        commit: String,

        /// Allow unproved builds (local dev only; fails if --publish is set)
        #[arg(long)]
        unproved: bool,

        /// Enforce strict publishing requirements (no --unproved, clean git tree, full pipeline)
        #[arg(long)]
        publish: bool,

        /// Path to checked AnTT logic folder (passed to contracts/theorem/typing/verdict)
        #[arg(long)]
        checked_logic: Option<String>,

        /// Path to the logic hashes file (required by contracts/theorem steps)
        #[arg(long)]
        logic_hashes: Option<String>,

        /// Logic libraries as NAME=FOLDER (repeatable)
        #[arg(long = "logic")]
        logic: Vec<String>,

        /// Optional path to a Base64 Ed25519 private key to sign rfe.cert.json
        #[arg(long)]
        sign_key: Option<String>,
    },
    /// Pass arguments directly to the prebuilt rattle compiler binary
    Compile {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    Build {
        /// Allow building an executable without a proof verdict
        #[arg(long)]
        unproved: bool,

        /// Optimize with -O3 for a release build
        #[arg(long)]
        release: bool,

        /// Override the output binary path (defaults to target/<name>)
        #[arg(short, long)]
        output: Option<String>,
    },

    /// Generate a new Ed25519 signing keypair (keep the private key out of git!)
    Keygen {
        #[arg(long, default_value = "rattle.key")]
        priv_key: String,

        #[arg(long, default_value = "rattle.pub")]
        pub_key: String,
    },

    /// Verify an existing rfe.cert.json signature locally
    VerifyCert {
        #[arg(long, default_value = "rfe.cert.json")]
        cert: String,

        #[arg(long)]
        pub_key: String,
    },

    /// Install a verified package from the RFE registry
    Install {
        /// Package name (e.g., demo)
        name: String,

        /// Optional version (defaults to latest)
        #[arg(long)]
        version: Option<String>,

        /// Registry base URL
        #[arg(long, default_value = "https://rfe-index.pages.dev")]
        registry: String,
    },

    /// Generate index + cert files to register a package via PR
    Register {
        /// Package name
        #[arg(long)]
        name: String,

        /// Package version (e.g. 0.1.0)
        #[arg(long)]
        version: String,

        /// Public download URL for the release tarball (.tar.gz)
        #[arg(long)]
        tarball_url: String,

        /// Path to the local tarball (.tar.gz) to hash
        #[arg(long)]
        tarball: PathBuf,

        /// Path to the signed rfe.cert.json
        #[arg(long, default_value = "rfe.cert.json")]
        cert: PathBuf,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    eprintln!("[WARNING] rattle v0.1.0 is experimental and unaudited. Run untrusted packages in an isolated container or VM.");

    match cli.command {
        Commands::Init { name } => {
            let manifest = manifest::RfeManifest::default_for(&name);
            for dir in [
                &manifest.layout.src,
                &manifest.layout.specs,
                &manifest.layout.proofs,
                &manifest.layout.lemmas,
            ] {
                fs::create_dir_all(dir)?;
            }

            let entry_path = Path::new(&manifest.entry);
            if !entry_path.exists() {
                let starter = format!(
                    "// Entry point for {name}\n\
                    // Replace with your implementation and AnTT contracts.\n\n\
                    fn main() {{\n\
                    }}\n"
                );
                fs::write(entry_path, starter)?;
            }
            manifest.save(Path::new("rfe.json"))?;
            println!(
                "Initialized RFE package '{name}' with rfe.json and {}",
                manifest.entry
            );
        }
       Commands::Verify {
            commit,
            unproved,
            publish,
            checked_logic,
            logic_hashes,
            logic,
            sign_key,
        } => {
            if publish && unproved {
                anyhow::bail!("Cannot combine --publish with --unproved. Publishing requires a full proof verdict.");
            }
            if unproved {
                eprintln!("WARNING: --unproved enabled; certificate is NOT valid for publishing.");
            }

            let manifest = manifest::RfeManifest::load(Path::new("rfe.json"))?;
            let compiler_bin = toolchain::find_compiler_bin()?;
            let compiler_sha = cert::sha256_file(&compiler_bin)?;

            let commit_sha = if commit == "HEAD" {
                cert::git_commit_sha()
            } else {
                commit
            };

            if publish && commit_sha == "unknown" {
                anyhow::bail!("Cannot publish without a valid Git commit SHA (commit_sha is 'unknown').");
            }

            let specs_sha256 = cert::sha256_dir(Path::new(&manifest.layout.specs))?;
            let proofs_sha256 = cert::sha256_dir(Path::new(&manifest.layout.proofs))?;

            let mut unproved_modules = Vec::new();
            if unproved {
                unproved_modules.push("<unproved-build>".to_string());
            } else {
                // Ensure target/verify exists for intermediate artifacts
                let verify_dir = Path::new("target/verify");
                fs::create_dir_all(verify_dir)?;

                let contracts_out = format!("target/verify/{}.contracts", manifest.name);
                let theorem_out = format!("target/verify/{}.theorem", manifest.name);
                let typing_out = format!("target/verify/{}.typing", manifest.name);
                let verdict_out = format!("target/verify/{}", manifest.name);

                let mut logic_args: Vec<String> = Vec::new();
            if let Some(dir) = &checked_logic {
                logic_args.push("--checked-logic".to_string());
                logic_args.push(dir.clone());
            }

            if logic_hashes.is_some() || !logic.is_empty() {
                // Manual override: use caller-provided --logic-hashes / --logic flags
                if let Some(file) = &logic_hashes {
                    logic_args.push("--logic-hashes".to_string());
                    logic_args.push(file.clone());
                }
                for lib in &logic {
                    logic_args.push("--logic".to_string());
                    logic_args.push(lib.clone());
                }
            } else {
                // Standalone default: auto-extract embedded logic bundle into ~/.cache/rattle/logic/
                let cache_root = dirs::cache_dir()
                    .unwrap_or_else(|| Path::new(".").to_path_buf())
                    .join("rattle");
                let bundle = toolchain::ensure_logic_bundle(&cache_root)?;

                logic_args.push("--logic-hashes".to_string());
                logic_args.push(bundle.hashes_path.to_string_lossy().into_owned());
                for name in &bundle.libraries {
                    logic_args.push("--logic".to_string());
                    logic_args.push(format!(
                        "{}={}",
                        name,
                        bundle.logic_dir.join(name).display()
                    ));
                }
            }                // 1. Check specs/ -> contracts
                let mut contracts_args = vec![
                    "contracts".to_string(),
                    "--crate-name".to_string(),
                    manifest.name.clone(),
                    "--output".to_string(),
                    contracts_out.clone(),
                ];
                contracts_args.extend(logic_args.clone());
                contracts_args.push(manifest.entry.clone());
                toolchain::run_compiler(&compiler_bin, &contracts_args)?;

                // 2. Check proofs/ -> theorem
                let mut theorem_args = vec![
                    "theorem".to_string(),
                    "--crate-name".to_string(),
                    manifest.name.clone(),
                    "--output".to_string(),
                    theorem_out.clone(),
                    "--contracts".to_string(),
                    contracts_out,
                ];
                theorem_args.extend(logic_args.clone());
                theorem_args.push(manifest.entry.clone());
                toolchain::run_compiler(&compiler_bin, &theorem_args)?;

                // 3. Type-check theorem MIR
                let mut typing_args = vec![
                    "typing".to_string(),
                    "--crate-name".to_string(),
                    manifest.name.clone(),
                    "--output".to_string(),
                    typing_out,
                ];
                typing_args.extend(logic_args.clone());
                typing_args.push(theorem_out.clone());
                toolchain::run_compiler(&compiler_bin, &typing_args)?;

                // 4. Link theorems & emit verified executable verdict
                let mut verdict_args = vec![
                    "verdict".to_string(),
                    "--crate-name".to_string(),
                    manifest.name.clone(),
                    "--output".to_string(),
                    verdict_out,
                ];
                verdict_args.extend(logic_args);
                verdict_args.push(theorem_out);
                toolchain::run_compiler(&compiler_bin, &verdict_args)?;
            }

            let mut cert_data = cert::RfeCertificate {
                package: manifest.name,
                version: manifest.version,
                commit_sha,
                tarball_sha256: String::new(),
                rfe_compiler_sha256: compiler_sha,
                specs_sha256,
                proofs_sha256,
                obligations_checked: 0,
                unproved_modules,
                signature_ed25519: None,
            };
            if let Some(key_path) = &sign_key {
                cert::sign_certificate(&mut cert_data, Path::new(key_path))?;
            }
            cert::write_certificate(Path::new("rfe.cert.json"), &cert_data)?;
            println!(
                "Wrote rfe.cert.json using compiler {}",
                cert_data.rfe_compiler_sha256
            );
        }
        Commands::Compile { args } => {
            let compiler_bin = toolchain::find_compiler_bin()?;
            toolchain::run_compiler(&compiler_bin, &args)?;
        }

        Commands::Build {
            unproved,
            release,
            output,
        } => {
            let manifest = manifest::RfeManifest::load(Path::new("rfe.json"))?;
            let out_file = output.unwrap_or_else(|| format!("target/{}", manifest.name));
            if let Some(parent) = Path::new(&out_file).parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)?;
                }
            }

            let mut args = vec![
                "build".to_string(),
                "--crate-name".to_string(),
                manifest.name.clone(),
                "--output".to_string(),
                out_file.clone(),
            ];

            if unproved {
                eprintln!("WARNING: --unproved enabled; output has no proof verdict.");
                args.push("--unproved".to_string());
            }
            if release {
                args.push("-O3".to_string());
            }

            args.push(format!("{}={}", manifest.name, manifest.entry));

            let compiler_bin = toolchain::find_compiler_bin()?;
            toolchain::run_compiler(&compiler_bin, &args)?;
            println!("Built {out_file}");
        }
        Commands::Keygen { priv_key, pub_key } => {
            cert::generate_keypair(Path::new(&priv_key), Path::new(&pub_key))?;
            println!("Generated Ed25519 keypair: {priv_key} (private, 0600) and {pub_key} (public)");
        }
        Commands::VerifyCert { cert: cert_path, pub_key } => {
            let raw = fs::read_to_string(&cert_path)?;
            let parsed: cert::RfeCertificate = serde_json::from_str(&raw)?;
            cert::verify_certificate(&parsed, Path::new(&pub_key))?;
            println!("OK: {cert_path} signature is valid.");
        }
        Commands::Install {
            name,
            version,
            registry,
        } => {
            let path = registry::install_package(&registry, &name, version.as_deref())?;
            println!("Installed {name} (verified Ed25519 + SHA-256) to {}", path.display());
        }
        Commands::Register {
            name,
            version,
            tarball_url,
            tarball,
            cert,
        } => {
            let msg = registry::generate_registration(&name, &version, &tarball_url, &tarball, &cert)?;
            println!("{msg}");
        }
    }

    Ok(())
}
