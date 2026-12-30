# Rattle for Everyone (RFE)

> **Experimental & Unaudited (v0.1.0):** RFE is an independent community project built around Anthropic's unmaintained Rattle research preview. It is **not** affiliated with Anthropic and has **not** undergone a formal security audit. Run verification on untrusted packages inside an isolated container or VM.

**Rattle for Everyone** makes it practical to share, verify, and install Rattle packages without spending hours bootstrapping a Bazel monorepo from scratch.

## Why RFE Exists

Anthropic released Rattle as a research preview with no package registry, no ongoing maintenance, and a multi-hour self-hosting bootstrap build requiring substantial RAM. RFE fills that distribution gap with a lightweight, cryptographically verified package layer so developers and researchers can test and share formally verified code in seconds.

## How It Works

- **Static sparse registry (`rfe-index`):** Read-only JSON index hosted on Cloudflare Pages (`https://rfe-index.pages.dev/`).
- **Local verification (`rattle-cli`):** Every install verifies the package's **Ed25519 certificate signature** and **SHA-256 tarball hash** locally before unpacking.
- **Zero-backend submissions:** Authors generate a ready-to-submit bundle locally instead of pushing credentials to a central server.

## Quick Start

## Install

### Arch Linux (AUR)

```sh
yay -S rattle-cli
# or: paru -S rattle-cli
```

### Init new project

```bash
rattle init <project-name>
```

for more documentation on the rattle CLI refer to [rattle-cli](/rattle-cli/README.md).
