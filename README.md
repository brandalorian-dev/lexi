# Lexi

Lexi is a free, open-source desktop word processor for substantial creative writing projects: a series of novels, or a collection of works that share characters, settings and research.

It brings together three ideas:

- a familiar, Word-like editor;
- manuscripts built from small files that you reorder to shape the narrative, as in Scrivener;
- a Compendium of characters, settings, organizations, systems and themes, linked to your text and to each other, as in Obsidian.

Projects are ordinary folders of Markdown files, so your writing stays readable without Lexi. Lexi runs on your own computer, needs no account and sends nothing anywhere.

> **Status:** early development. Version 0.2, for Linux and Windows, is there to try: you can write in a project, keep a Compendium, link your files and reorder a manuscript as cards, but much is missing, such as spelling, search in the whole project and export. The Windows app is not signed yet, so Windows warns about it or blocks it. See the [releases](https://github.com/brandalorian-dev/lexi/releases) and the [project plan](docs/plans/PROJECT_PLAN.md).

## Vocabulary packs

The `lexi pack` tool, for writing word libraries sorted by topic, can already be used: see [Writing vocabulary packs](docs/packs.md). Lexi will show the packs in a later version.

## Platforms

Windows and Linux. macOS may follow after 1.0.

## Building from source

You need [Rust](https://rustup.rs/) (stable), [Node.js](https://nodejs.org/) 22.12 or later with [pnpm](https://pnpm.io/), and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
cd app
pnpm install
pnpm tauri dev      # run the app
```

```sh
cargo test --workspace   # Rust tests
pnpm --dir app test      # interface tests
```

The ODF and EPUB standards used during development are not stored in the repository. To download them into `docs/standards/`:

```sh
node scripts/fetch-standards.mjs
```

## License

[Apache-2.0](LICENSE)
