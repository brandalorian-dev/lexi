# ADR-0002: Windows and Linux; macOS after 1.0

Status: Accepted, 2026-12-19 (owner)

## Context

The owner first chose Windows, macOS and Linux from the first version. No Mac is available for testing, and macOS releases also need a paid Apple developer account for signing and notarization.

## Decision

Lexi 1.0 supports Windows and Linux, both tested in CI and released from the first pre-release. macOS moves to the after-1.0 list.

## Consequences

- The two webviews are WebView2 (Chromium) on Windows and WebKitGTK on Linux. Everything must work in both, so Chromium-only APIs are not used.
- Code stays portable where a portable way exists, so macOS can be added later without rework.
- Windows code signing is decided at M10; until then installers are unsigned and Windows shows a warning when they run.
- **Changed on 2026-12-22** (owner): installers wait until close to M10 too. Pre-releases before that are the plain, unsigned app.
- **Changed on 2026-12-24** (owner): the first pre-release, 0.1, is published for Linux only, because the Windows app has not been checked by hand since the first step of M2. CI still tests both systems.
