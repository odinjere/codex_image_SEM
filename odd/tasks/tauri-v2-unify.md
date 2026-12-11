# SEM viewer: unify on Tauri v2

Unify `~/Rust/sem-viewer` (uncommitted Tauri v2 re-scaffold, March) and
`codex_image_SEM/sem-viewer` (Tauri v1 plus the July fixes) into this repository, migrated to
Tauri v2. Branch: `feat/tauri-v2-unify` (both July fix branches already merged).

## Specs

- S1: User request (verbatim): "quiero que analisis ambos proyectos y los conviertas en uno solo y despues borra el que sobre"
- S2: User decision (verbatim option): "codex_image_SEM migrado a v2 (Recomendado)" — "Mergeo los fixes de julio en main, migro a Tauri v2 tomando como referencia la config de sem-viewer y después borro sem-viewer."
- S3: `sem-viewer/src-tauri` uses Tauri 2 (`tauri`, `tauri-build` 2.x plus only the plugins the code actually uses), `tauri.conf.json` in the v2 schema, and `capabilities/` granting only the needed permissions. `~/Rust/sem-viewer` is a read-only reference for the v2 config.
- S4: The frontend uses `@tauri-apps/api` v2 and `@tauri-apps/cli` v2 (plus v2 plugin packages where needed); imports are updated to the v2 modules.
- S5: Every behavior from the July fixes is kept (unified file open, DM3 metadata, CSV escaping, parallel particles, error handling, contrast state, undo, OffscreenCanvas cache).
- S6: Checks pass: `cargo test` and `cargo clippy` in `sem-viewer/src-tauri`, `npm test` and `npm run build` in `sem-viewer`.
- S7: Anything worth keeping that exists only in `~/Rust/sem-viewer` (README content, `.gitignore`, `.vscode/extensions.json`) is brought over.

## Tasks

- T1 (S2-S7): migrate to Tauri v2 — route: gentle-ai-worker — commit: pending

## Log

- L1: "quiero que analisis ambos proyectos y los conviertas en uno solo y despues borra el que sobre"
- L2: `~/Rust/sem-viewer` misplaced frontend `.ts` files under `src-tauri/src/`; do not copy that layout.
- L3: T1 worker: frontend only uses `invoke` + dialog `open`/`save`; all file I/O is in Rust commands, so only `tauri-plugin-dialog` is added and capabilities grant `core:default`, `dialog:allow-open`, `dialog:allow-save` (no fs/shell).
- L4: Pre-existing on base: `src/index.html` loaded `/src/main.ts` while Vite `root` is `src`, so `npm run build` failed; fixed to `/main.ts`.
- L5: Pre-existing on base, untouched by T1: `cargo clippy --all-targets -- -D warnings` fails with 9 lints in `formats.rs` (unused imports, needless `mut`, dead `FormatInfo`/`detect_format`) and `particles.rs` (unused `h`, too_many_arguments, 2x needless_range_loop). S6 clippy is open pending a decision.
