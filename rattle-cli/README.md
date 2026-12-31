# rattle-cli (v0.1.0)

> **Experimental & Unaudited:** `rattle` v0.1.0 is an early, unaudited CLI for Rattle for Everyone (RFE). Run verification on untrusted packages inside an isolated container or VM.

Command-line client for installing, verifying, and registering packages against a static RFE registry.

## Install

```sh
brew install rfe-org/tap/rattle
```

## From Source

building the rattle cli from source

```bash
cd rattle-cli
cargo build --manifest-path Cargo.toml
```

## Commands

### help

```bash
rattle -h
```

### install

Downloads a package from the registry, verifies its Ed25519 certificate signature and SHA-256 tarball hash locally, and unpacks it to ~/.cache/rattle/packages/<pkg>-<version>/.

```bash
rattle install <pkg> --registry [https://rfe-index.pages.dev/](https://rfe-index.pages.dev/)
```

### verify

Verifies the current package and generates a signed rfe.cert.json for publishing (strict proof checking; no --unproved).

```bash
rattle verify --publish --sign-key ~/.config/rattle/signing.key
```

### register

Hashes a local release tarball and generates a ready-to-submit rfe-submission/ bundle (index/<pkg>.json and certs/<pkg>/<ver>.cert.json).

```bash
rattle register \
  --name <pkg> \
  --version <ver> \
  --tarball-url <github-release-url> \
  --tarball <pkg>-<ver>.tar.gz \
  --cert rfe.cert.json
```

### Init

Creates a new rattle project.

```bash
rattle init <project-name>
```
