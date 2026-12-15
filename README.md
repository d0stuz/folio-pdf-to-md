# Folio

[![Release](https://img.shields.io/github/v/release/d0stuz/folio-pdf-to-md)](https://github.com/d0stuz/folio-pdf-to-md/releases/latest)
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/License-AGPL--3.0--or--later-blue.svg)](LICENSE)
[![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-d0stuz-D97706?logo=buy-me-a-coffee&logoColor=white)](https://buymeacoffee.com/d0stuz)

Pure-Rust PDF to Markdown Studio built with [Tauri v2](https://v2.tauri.app/), React 19, TypeScript, and Tailwind CSS.

## Features

- **Pure-Rust PDF Parsing:** Converts PDFs locally using `lopdf` with zero external runtime dependencies.
- **Custom ToUnicode CMap Support:** Accurate decoding for custom font encodings, including Turkish characters.
- **Structured Markdown Output:** Preserves headings, lists, tables, links, and optional YAML frontmatter.
- **Page Range Filtering:** Convert full documents or specific page ranges (e.g., `1-3, 5`).
- **Image Extraction:** Extracts embedded images to `<document>_assets/` alongside the exported Markdown.
- **Single & Batch Export:** Export individual `.md` files or batch-convert multiple PDFs into a target folder.
- **Live Preview:** Split/preview Markdown rendering powered by `react-markdown` and `remark-gfm`.
- **Hardened Parser:** Guards against flate decompression bombs, huge image dimensions, malformed CMaps, and unsafe URI schemes.

## Screenshots

| Split View (Light) | Split View (Dark) |
| :---: | :---: |
| ![Folio Split View Light](docs/screenshots/01-split-light.png) | ![Folio Split View Dark](docs/screenshots/02-split-dark.png) |

| Welcome & Conversion Options |
| :---: |
| ![Folio Welcome Screen](docs/screenshots/03-welcome.png) |

## Download & Installation

Pre-built desktop binaries for **Windows** and **Linux** are published on the [GitHub Releases](https://github.com/d0stuz/folio-pdf-to-md/releases/latest) page:

- **Windows (x64):**
  - `Folio_*_x64-setup.exe` — Standard NSIS installer.
  - `Folio_*_x64-portable.exe` — Standalone portable executable (no installation required).
- **Linux (x64):**
  - `Folio_*_amd64.AppImage` — Portable AppImage (`chmod +x Folio_*_amd64.AppImage`).

> **Windows SmartScreen Note:** Folio is an open-source project and its Windows binaries are currently unsigned. If Windows Defender SmartScreen shows *"Windows protected your PC"*, click **More info** → **Run anyway** to proceed.

### Verification (SHA-256 & Build Provenance)

All release binaries are built publicly in GitHub Actions so anyone can inspect the build logs. Every release includes `SHA256SUMS.txt` and GitHub Build Provenance Attestations:

```bash
# Verify SHA-256 checksum (Linux)
sha256sum -c SHA256SUMS.txt

# Verify GitHub build provenance (requires GitHub CLI)
gh attestation verify <downloaded-file> --owner d0stuz
```

```powershell
# Verify SHA-256 checksum (Windows PowerShell)
Get-FileHash .\Folio_*_x64-portable.exe -Algorithm SHA256
```

## Prerequisites

- **Node.js** 20+
- **Rust** stable toolchain (`rustup`)
- **Tauri v2 system dependencies** — see the [Tauri Prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (on Linux: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`, `libssl-dev`, `libgtk-3-dev`).

## Development & Build

```bash
# Install frontend dependencies
npm install

# Start Tauri development app
npm run tauri dev

# Build frontend only (TypeScript check + Vite bundle)
npm run build

# Run Rust unit tests
cargo test --manifest-path src-tauri/Cargo.toml

# Build production desktop bundle
npm run tauri build
```

## Project Structure

```text
.
├── src/                  # React + TypeScript frontend
├── src-tauri/            # Tauri v2 + pure-Rust PDF converter backend
│   └── src/converter/    # Parser, CMap, structure, image extraction, tests
├── docs/design/MASTER.md # UI design system specification
└── .github/workflows/    # CI and Release workflows (Ubuntu + Windows)
```

## Design System

See [docs/design/MASTER.md](docs/design/MASTER.md) for color palette, typography, spacing, and component guidelines.

## Support

If Folio saves you time, you can support its development on [Buy Me a Coffee](https://buymeacoffee.com/d0stuz).

## License

Copyright (C) 2026 d0stuz

This project is licensed under the **GNU Affero General Public License v3.0 or later** (`AGPL-3.0-or-later`). See [LICENSE](LICENSE) for the full license text.
