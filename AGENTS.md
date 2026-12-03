# Repository Guidelines

## Project Structure & Module Organization

KimDog Controller is a Tauri 2 desktop app with a Svelte 5 and TypeScript frontend and a Rust backend. The UI starts at `src/main.ts` and `src/App.svelte`. Screens live in `src/lib/pages/`, reusable UI in `src/lib/components/`, and global styles in `src/app.css`.

The backend lives in `src-tauri/src/`. Tauri commands are exposed through `commands.rs` and registered in `lib.rs`. Device protocols, telemetry, and RGB logic have dedicated modules. Web assets live in `public/`, while bundled desktop icons and game resources live in `src-tauri/icons/` and `src-tauri/resources/`.

## Build, Test, and Development Commands

Run these commands from the repository root. See the README for platform prerequisites, including Visual C++ Build Tools and WebView2 on Windows.

- `npm ci` installs the locked frontend dependencies.
- `npm run tauri dev` starts the desktop app and its Vite dev server. Use `npm run dev` for frontend-only work.
- `npm run build` builds the frontend. `npm run tauri build` builds and bundles the desktop app.
- `cargo test --manifest-path src-tauri/Cargo.toml` runs the Rust tests.

## Coding Style & Naming Conventions

Use four-space Rust indentation and check formatting with `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`. Use `snake_case` for Rust modules and functions. Follow the surrounding TypeScript and Svelte style, including two-space indentation, `camelCase` variables, and PascalCase component filenames such as `WheelbasePage.svelte`. Keep Tauri command names and payloads aligned with their frontend `invoke` calls.

## Testing Guidelines

Place Rust unit tests alongside the code in `#[cfg(test)]` modules. Use `#[test]` and descriptive `snake_case` names that state the expected behavior. For UI changes, build the frontend and exercise the affected flow in the desktop app. For hardware changes, record the OS and device used for manual verification.

## Commit & Pull Request Guidelines

Git history uses short subjects such as `Update README.md` and `Update #2`. Keep subjects concise and name the affected feature or behavior. In pull requests, summarize the change, list verification performed, link related issues when available, and include screenshots for visible UI changes.
