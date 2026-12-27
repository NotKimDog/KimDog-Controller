# KimDog Controller

Tauri 2 desktop app with a Svelte 5 + TypeScript frontend (`src/lib/pages/`, `src/lib/components/`) and a Rust backend (`src-tauri/src/`).

## Commands
- Check Rust backend: `cargo check --manifest-path src-tauri/Cargo.toml --message-format=short`
- Run Rust tests: `cargo test --manifest-path src-tauri/Cargo.toml -- --nocapture`
- Lint Rust: `cargo clippy --manifest-path src-tauri/Cargo.toml --message-format=short`
- Check Rust format: `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`
- Build frontend: `npm run build`

## Conventions & Token Rules
- Keep Tauri command names and payloads in `src-tauri/src/commands/` (registered in `lib.rs`) aligned with frontend `invoke` calls.
- Follow existing conventions: 4-space Rust indent (`snake_case`), 2-space Svelte/TS indent (`camelCase` vars, PascalCase page/component filenames like `WheelbasePage.svelte`).
- Always pass `--manifest-path src-tauri/Cargo.toml` and `--message-format=short` to `cargo` commands to avoid verbose output.
- Never read or scan `src-tauri/target/`, `node_modules/`, `dist/`, `builds/`, `Cargo.lock`, or `package-lock.json`.
- Target specific files directly rather than broad repo-wide scans.
