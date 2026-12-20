# ADR-0005: Tauri 2 with Svelte 5 and TypeScript

Status: Accepted, 2026-12-19 (owner)

## Context

Lexi needs a desktop window with panes, a tree, drag-and-drop cards and a graph around the editor. The summary proposed Rust with Tauri 2. For the interface, Svelte 5 and React were compared in detail; SolidJS was also offered.

## Decision

The app is a Tauri 2 application. The interface around the editor is written in Svelte 5 with TypeScript. Tauri 3, in alpha at the time, is not used.

## Consequences

- Less interface code to read and review than with React, and Svelte stays out of the way of the hand-built editor surface.
- Fewer ready-made components: the Explorer tree with drag-reorder and some dialogs will be written by hand. The graph view can use Svelte Flow or a canvas library (chosen in M9).
- Claude Code occasionally writes Svelte 4 idioms; code must use Svelte 5 runes.
- Tauri's capabilities limit what the interface may call; each command is granted explicitly.
