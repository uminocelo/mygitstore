# MyPlaystore

Desktop app for managing a local library of git repositories like a store shelf.

## Stack
- **Shell:** Tauri 2
- **Frontend:** Svelte 5 + TypeScript + Vite
- **Backend:** Rust (`src-tauri/`)

## Development

```bash
npm install
npm run tauri dev
```

If you have `cargo-tauri` installed globally, you can also run `cargo tauri dev`.

## Local CI Checks

Run these before merging:

```bash
# Rust format, unit tests, and build
cd src-tauri && cargo fmt --check && cargo test

# Frontend typecheck and tests
npm run check && npm test

# Full desktop bundle (macOS)
npm run tauri build
```
