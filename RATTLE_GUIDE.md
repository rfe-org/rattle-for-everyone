# Rattle for Everyone (RFE)

> [!WARNING]
> **Experimental & Unaudited (v0.1).** Both RFE and the underlying Rattle/AnTT toolchain are not security audited and have known holes. Do **not** use them for production deployments or to verify untrusted or malicious code.
>
> **Independent Project Notice:** Rattle for Everyone (RFE) is an independent community project forked from Anthropic’s open-source [Rattle](https://github.com/anthropics/rattle) research preview. It is **not** affiliated with, endorsed by, or maintained by Anthropic PBC.

**Rattle for Everyone (RFE)** makes Rattle accessible on everyday hardware—like an 8 GiB RAM laptop—without requiring a 32 GiB+ recursive bootstrap or wrestling with separate `antt` and `rattle` commands.

### What RFE Changes

- **Single standalone `rattle` binary:** Our Rust CLI (`rattle-cli/`) embeds the verified, prebuilt compiler binary directly and extracts it on first run to `~/.cache/rattle/`, verifying its SHA-256 checksum (`f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0`). No `bootstrap.sh` required for normal development.
- **Project manifest (`rfe.json`) & certificates (`rfe.cert.json`):** Standardized package layout (`src/`, `specs/`, `proofs/`, `lemmas/`) and reproducible verification certificates.
- **Upstream preservation:** The compiler, AnTT proof assistant, and formal x86 model remain available in their original folders for auditing and reproducibility.

---

## Repository Layout

| Folder | Contents |
|---|---|
| [`rattle-cli/`](rattle-cli/) | Unified standalone Rust CLI (`rattle`) wrapping the prebuilt compiler, `rfe.json`, and `rfe.cert.json` |
| [`rattle/`](rattle/README.md) | The Rattle language: compiler, program logic, standard library, and examples |
| [`antt/`](antt/README.md) | AnTT, the dependent type theory and proof assistant in which contracts and proofs are written |
| [`x86-model/`](x86-model/README.md) | A formal model of x86 processors and Linux processes, in both Lean and AnTT |

---

## Quick Start

### Install / Build the Standalone CLI

Instead of running the full multi-stage compiler bootstrap, build the lightweight Rust wrapper around the verified prebuilt binary:

```bash
cd rattle-cli
# Place the verified prebuilt compiler at assets/rattle-compiler
cargo build --release
