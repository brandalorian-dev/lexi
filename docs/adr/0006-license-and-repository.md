# ADR-0006: Apache-2.0, public repository, standards fetched not committed

Status: Accepted, 2026-12-19 (owner)

## Context

Lexi is free, open-source software. The options were Apache-2.0, MIT, GPL-3.0 and MPL-2.0. Development uses the ODF 1.4 and EPUB 3.3 standards, which are copyrighted OASIS and W3C documents.

## Decision

- Lexi is licensed under Apache-2.0.
- The repository is public on GitHub from the start.
- `docs/standards/` is git-ignored. `scripts/fetch-standards.mjs` downloads the documents from OASIS and W3C, checking the OASIS files against SHA-256 sums.

## Consequences

- Apache-2.0 includes a patent grant and is compatible with the MIT and Apache libraries Lexi is likely to use. Others may build closed products from Lexi.
- Dependencies must have licenses compatible with Apache-2.0; copyleft libraries need a decision first.
- Nothing under `docs/standards/` may ever be committed.
