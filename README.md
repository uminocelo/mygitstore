# MyGitStore

**Manage all your local Git repositories like an App Store.**

MyGitStore is a fast, native macOS desktop app built with **Tauri 2**, **Svelte 5**, and **Rust**. It turns your local workspace folders into a clean, searchable store shelf — with live branch/ahead/behind status, one-click Fetch/Pull/Push, a multi-lane colored Git Graph, Pull Requests & GitHub Actions integration, background sync, and an ephemeral GitHub catalog to clone missing repos in one click.

---

## Features

- **App Store-Style Library Shelf** — Browse your local Git repositories with clean cards, status badges (`Up to date`, `Updates`, `Ahead`, `Dirty`), search, and shelf filters.
- **Multi-Workspace Profiles** — Switch seamlessly between personal and organization folders (e.g. `~/Documents/Github/personal`, `~/Documents/Github/org`) or import subdirectories automatically.
- **Repository Detail Page**
  - **Colored Multi-Lane Git Graph** — Continuous per-branch SVG rails, smooth Bezier branch/merge connectors, branch color legend, and a **View full history** modal (up to 500 commits).
  - **Pull Requests & GitHub Actions** — View recent open/merged PRs and workflow runs via `gh`, with one-click links to GitHub.
  - **Branches, Worktrees, Remotes & Working Tree** — Compact previews with **Liquid Glass** "Show all" modals.
- **Ephemeral GitHub Catalog** — List repositories across one or more GitHub accounts/orgs that aren't cloned locally yet and clone them straight into your active workspace.
- **Background Sync Daemon & Menu Bar Tray** — Optional periodic `git fetch` across all workspaces, macOS menu bar tray mode, and optional Login Item (`LaunchAgent`).
- **Favorite Tools Integration** — Configure your preferred editor (VS Code, Cursor, Zed, Windsurf, or custom CLI) and terminal (Terminal, iTerm2, Warp, Ghostty, WezTerm, or custom).

---

## System Requirements

| Requirement | Details |
| :--- | :--- |
| **OS** | macOS 11 (Big Sur) or later — Apple Silicon (`arm64`) & Intel (`x86_64`) |
| **Git** | `git` installed and available on `PATH` |
| **GitHub CLI (Optional)** | [`gh`](https://cli.github.com/) (`brew install gh` + `gh auth login`) for Pull Requests, GitHub Actions, and the Remote GitHub Catalog |
| **Build from Source** | Node.js 20+, npm, and Rust toolchain (`rustup`) |

---

## Download & Install

### Option 1: Download `.dmg` (macOS)
1. Download the latest `MyGitStore_*.dmg` from the [**GitHub Releases**](https://github.com/uminocelo/myplaystore/releases/latest) page (or from the [project website](https://uminocelo.github.io/myplaystore/)).
2. Open the `.dmg` and drag **MyGitStore.app** into **Applications**.
3. If macOS Gatekeeper warns on first launch for an unsigned build, right-click **MyGitStore.app** → **Open**, or run:
   ```bash
   xattr -cr /Applications/MyGitStore.app
   ```

### Option 2: Build from Source

```bash
git clone https://github.com/uminocelo/myplaystore.git
cd myplaystore
npm install
npm run tauri build -- --bundles dmg,app
```

The built `.app` and `.dmg` will be in `src-tauri/target/release/bundle/`.

---

## Development & Verification

```bash
# Start desktop app in dev mode
npm run tauri dev

# Rust formatting & unit tests
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml

# Frontend typecheck & unit tests
npm run check
npm test
```

---

## Security & Privacy

- **Local-First & Zero Telemetry** — Preferences are stored locally in `~/Library/Application Support/com.uminocelo.mygitstore/prefs.json`. No analytics or external servers are contacted other than your own `git` remotes and local `gh` CLI.
- **No Shell Interpolation** — All `git`, `gh`, `launchctl`, editor, and terminal invocations use strict argv-only process execution in Rust.
- **Path Traversal Guards** — Every repository operation validates that the target path resolves inside the active workspace root, and clone targets validate single-segment folder names.
- **Credential Redaction** — Embedded URL credentials in stderr/remote output are stripped before reaching logs or UI state.
