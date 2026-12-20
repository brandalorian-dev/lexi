# M0 plan: Foundations

Status: **done**, 2026-12-19 (results in section 6). Parent: [PROJECT_PLAN.md](PROJECT_PLAN.md), section 5.

## 1. Goal

Set up everything later milestones build on: the repository, the decision records, the Rust workspace, an empty Tauri + Svelte window with light and dark themes, the standards fetch script and CI on Windows and Linux.

**Done when:** CI is green on Windows and Linux, and the empty window opens on each.

## 2. Steps

| Step | Delivers |
|---|---|
| 0 | This plan |
| 1 | Repository basics: `git init` (branch `main`), `.gitignore`, `.gitattributes` (LF everywhere), `.editorconfig`, Apache-2.0 `LICENSE` and `NOTICE`, `README.md`, a root `CLAUDE.md` replacing the empty `claude/CLAUDE.md`, `rust-toolchain.toml` |
| 2 | Decision records in `docs/adr/` for the architectural choices in PROJECT_PLAN section 2 |
| 3 | `scripts/fetch-standards.mjs`: downloads the ODF 1.4 documents and schemas (checked against SHA-256 sums) and the EPUB 3.3 documents into the git-ignored `docs/standards/` |
| 4 | Cargo workspace with the seven crates from PROJECT_PLAN 4.6 as stubs, each with a passing test; `lexi-core` also builds for `wasm32-unknown-unknown` |
| 5 | Tauri 2 + Svelte 5 shell in `app/`: three-pane placeholder layout (Explorer, main pane, Information pane) and status bar, theme that follows the system with a Light / Dark / System override, and a smoke mode for CI |
| 6 | CI in GitHub Actions on `windows-latest` and `ubuntu-24.04` |
| 7 | Wrap-up: check the done criteria, update the plans |

Each step is one commit, and after the GitHub repository exists, one pull request. Claude asks before committing, creating the repository or pushing.

## 3. Details

### 3.1 Toolchain (Claude's choices; the owner may overrule)

| Item | Choice | Why |
|---|---|---|
| Rust | `stable` channel in `rust-toolchain.toml`, with `rustfmt`, `clippy` and the `wasm32-unknown-unknown` target | Same toolchain locally and in CI without pinning a version that needs bumping |
| Tauri | 2.x (2.13 at the time of writing). Tauri 3 is in alpha and is not used | The plan chose Tauri 2 |
| Frontend | Plain Vite + Svelte 5 + TypeScript, no SvelteKit | A desktop app with one window needs no router or server rendering |
| Package manager | pnpm, with the version pinned in `package.json` (`packageManager`) | Already installed; fast and strict about dependencies |
| Unit tests | `cargo test`, Vitest | As in PROJECT_PLAN section 7 |
| Scripts | Node (`.mjs`) | Node is needed for the frontend anyway and runs the same on Windows and Linux |
| App identifier | `io.github.brandalorian-dev.lexi` | Tauri needs a reverse-domain identifier; this one follows the GitHub account and needs no domain |

### 3.2 Smoke mode

When the app starts with `LEXI_SMOKE=1`, the Svelte page calls a `smoke_ready` command once it has mounted, and the backend exits with code 0. If that has not happened within 30 seconds, it exits with code 1. CI runs this on Windows and, under `xvfb-run`, on Linux. A passing run proves the window opened and the webview loaded the interface.

### 3.3 CI jobs

1. **rust** (Windows, Linux): `cargo fmt --check`, then `cargo clippy -D warnings` and `cargo test` for the seven crates (the workspace's default members, which leave out the Tauri shell), and a `wasm32-unknown-unknown` build of `lexi-core` and `lexi-wasm`.
2. **app** (Windows, Linux): `pnpm install --frozen-lockfile`, `svelte-check`, Vitest, `pnpm tauri build --debug --no-bundle` (Vite build plus the shell with the interface embedded), Clippy on the shell, then the smoke run.

Linux installs `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `librsvg2-dev`, `libsoup-3.0-dev` and `xvfb`. Cargo and pnpm caches are kept between runs.

### 3.4 Standards fetch

The script reads a list of files with their URL, target path and, for the OASIS files, a SHA-256 sum. It skips files that already match, so it is safe to re-run, and stops with an error on a checksum mismatch. The W3C EPUB pages are saved from their "latest version" addresses without a checksum, because W3C updates those pages in place.

The local ODF schema copies in `docs/standards/schemas/` differ from the OASIS originals (probably saved with Windows line endings), so the first run replaces them with the originals.

## 4. Linux checks on the owner's machine

CI covers Linux. To also open the window locally through WSLg, Ubuntu-24.04 in WSL needs the WebKitGTK packages, which needs the owner's `sudo`:

```
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libsoup-3.0-dev build-essential
```

WSL also needs its own pnpm, because `pnpm` there resolved to the Windows copy. Node 25 and later no longer ship Corepack, so pnpm is installed into the home folder without `sudo`: `npm install -g --prefix ~/.local pnpm@12.21.0`. Ubuntu puts `~/.local/bin` first on the PATH in login shells.

Done on 2026-12-19: the packages and pnpm are installed, and the app builds and passes the smoke test in WSL (window shown through WSLg).

## 5. Findings

- **Smart App Control blocks the Tauri shell build on the owner's Windows machine.** A hello-world binary and all seven `crates/` (including their tests and the WebAssembly build) build and run natively. Building `lexi-app` fails because Smart App Control blocks build scripts of Tauri's dependencies (`erased-serde` on one run, `cookie` on the next: os error 4551). Consequences:
  - The crates are built and tested natively on Windows.
  - The app is built and run locally in WSL (Linux build, window shown through WSLg), which needs the packages in section 4.
  - Windows builds of the app are covered by CI, whose runners have no Smart App Control. Whether a CI-built `lexi-app.exe` may run on the owner's machine is untested; signing (open at M10) is the likely fix.
- svelte-check's TypeScript 7 support is experimental and needs an extra plugin, so the frontend uses TypeScript 6 for now.
- `lexi/src/` is an empty folder that is not in the planned layout. It is left alone; git does not track empty folders.

## 6. Results

M0 met its done criteria on 2026-12-19.

- **CI green on Windows and Linux:** all four jobs passed on `main` after the last merge ([run 50568481246](https://github.com/brandalorian-dev/lexi/actions/runs/50568481246)).
- **Window opens on each:** the smoke test logged `lexi smoke: interface loaded` on `windows-latest` and, under `xvfb-run`, on `ubuntu-24.04`. Locally, the window opened in WSL through WSLg from the clone at `~/code/lexi`. On Windows the proof comes from CI only (section 5).
- **Pull requests:** steps 0–1 were the first commit on `main`; steps 2–6 were #1–#5 and step 7 is #6. ADR-0009 was accepted by the owner.
- **Lesson:** deleting a merged branch closed the stacked pull request based on it (#4). It was reopened, retargeted to `main` and merged. CLAUDE.md now says to retarget before deleting.
