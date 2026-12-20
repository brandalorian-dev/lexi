# ADR-0009: Build toolchain: stable Rust, Vite, pnpm, Node scripts

Status: Accepted, 2026-12-19 (proposed by Claude, accepted by the owner)

## Context

M0 needs a build setup that behaves the same on Windows, Linux and in CI, and is simple for one developer to keep up to date.

## Decision

- **Rust:** the `stable` channel in `rust-toolchain.toml`, with `rustfmt`, `clippy` and the `wasm32-unknown-unknown` target. One Cargo workspace at the repository root holds the crates and the Tauri shell.
- **Frontend:** plain Vite with Svelte 5 and TypeScript, without SvelteKit, because a single-window desktop app needs no router or server rendering. TypeScript stays on 6.x until svelte-check's TypeScript 7 support is no longer experimental.
- **Package manager:** pnpm, with its version pinned through the `packageManager` field.
- **Tests:** `cargo test` and Vitest.
- **Development scripts:** Node `.mjs` files, since Node is already required and runs the same on every system.
- **CI:** GitHub Actions on `windows-latest` and `ubuntu-24.04`.

## Consequences

- No extra tools beyond Rust, Node and pnpm are needed to build and test.
- Following `stable` means a new Rust release can raise new Clippy warnings in CI; they are fixed when they appear rather than avoided by pinning.
