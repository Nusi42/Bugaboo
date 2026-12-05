# Tech stack

Latest stable versions, checked against crates.io and npm on **2026-10-04**. Lockfiles pin exact versions; updates are deliberate (Renovate-style pull requests, reviewed). Every direct dependency also needs an entry in `docs/third-party/` (coding-standards §5).

## Toolchain

| Tool | Version | Notes |
|------|---------|-------|
| Rust | 1.97.1 | edition 2024; `rust-toolchain.toml` pins it |
| Node.js | 26.x | for building the browser app and tooling only; not needed to run Bugaboo |
| npm | 11.x | workspaces for `web/` |
| TypeScript | 7.0.2 | native compiler |

## Server (Rust crates)

| Area | Crate | Version | License |
|------|-------|---------|---------|
| Async runtime | tokio | 1.54.1 | MIT |
| HTTP | axum | 0.8.9 | MIT |
| HTTP middleware | tower-http | 0.7.1 | MIT |
| Rate limits | own fixed-window limiter in `bb-api` (`tower_governor` 0.8.0 was considered, see architecture §7) | none | none |
| TLS | rustls / tokio-rustls | 0.23.46 / 0.26.6 | Apache-2.0/MIT/ISC |
| Certificates (ACME) | instant-acme | 0.8.5 | Apache-2.0 |
| Database access | sqlx | 0.9.0 | MIT/Apache-2.0 |
| Query builder | sea-query + sea-query-sqlx | 1.0.2 + 0.9.1 | MIT/Apache-2.0 |
| OpenAPI | utoipa + utoipa-axum | 6.0.0 + 0.3.0 | MIT/Apache-2.0 |
| Serialization | serde | 1.0.229 | MIT/Apache-2.0 |
| Config file | toml | 1.1.6 | MIT/Apache-2.0 |
| CLI | clap | 4.6.7 | MIT/Apache-2.0 |
| Windows service | windows-service | 0.8.1 | MIT/Apache-2.0 |
| Passwords | argon2 | 0.6.0 | MIT/Apache-2.0 |
| Passkeys | webauthn-rs | 0.6.2 | MPL-2.0 (allowed, unmodified) |
| Two-step codes | totp-rs | 6.0.0 | MIT |
| Company sign-in | openidconnect | 4.0.1 | MIT |
| Tokens (JWT) | jsonwebtoken | 11.1.0 | MIT |
| Encryption | chacha20poly1305 | 0.11.0 | MIT/Apache-2.0 |
| Hashing / MAC | sha2 / hmac | 0.11.0 / 0.13.0 | MIT/Apache-2.0 |
| Random | rand | 0.10.3 | MIT/Apache-2.0 |
| IDs | uuid (v7) | 1.27.0 | MIT/Apache-2.0 |
| Dates and time zones | jiff | 0.2.37 | MIT/Unlicense |
| Errors | thiserror | 2.0.21 | MIT/Apache-2.0 |
| Logging | tracing | 0.1.44 | MIT |
| Markdown | pulldown-cmark | 0.13.6 | MIT |
| HTML writing | own writer over pulldown-cmark's events, one allow list (ADR-0011); no HTML parser | — | — |
| Embedded web app | rust-embed | 8.12.0 | MIT |
| File type detection | infer | 0.22.0 | MIT |
| Image previews | image | 0.25.10 | MIT/Apache-2.0 |
| PDF previews | hayro | 0.8.0 | MIT/Apache-2.0 (the fonts it embeds: BSD-3-Clause, notice in the register) |
| Free room on the disk | fs4 | 1.1.0 | MIT/Apache-2.0 |
| Memory limit of the preview child | cap (every system), rlimit (Linux) | 0.1.2 / 0.11.0 | MIT/Apache-2.0 |
| File storage (S3) | rusty-s3 (signs; `ureq` sends) | 0.12.0 | BSD-2-Clause |
| E-mail | lettre | 0.11.23 | MIT |
| MCP | none (the few messages of the protocol are written in `bb-mcp`, ADR-0042 amendment) | | |
| WebAssembly | wasm-bindgen | 0.2.129 | MIT/Apache-2.0 |
| Tests | proptest / insta | 1.11.0 / 1.49.0 | MIT/Apache-2.0 |

Exact license strings are confirmed by `cargo deny` and recorded in the third-party register; this table is a planning overview.

## Browser app (npm packages)

| Area | Package | Version | License |
|------|---------|---------|---------|
| UI library | react / react-dom | 19.3.0 | MIT |
| Build | vite | 8.3.3 | MIT |
| Routing | @tanstack/react-router | 1.170.41 | MIT |
| Server data | @tanstack/react-query | 5.104.1 | MIT |
| Accessible components | react-aria-components | 1.21.1 | Apache-2.0 |
| Document editor | @tiptap/react (ProseMirror) | 3.31.4 | MIT |
| Message formatting | intl-messageformat | 12.1.2 | BSD-3-Clause |
| API types | openapi-typescript | 7.13.0 | MIT |
| API client | openapi-fetch + openapi-react-query | 0.17.0 + 0.5.4 | MIT |

## Quality and compliance tooling

| Purpose | Tool | Version | License |
|---------|------|---------|---------|
| TS/JS/JSON format | oxfmt | 0.71.0 | MIT |
| TS lint | oxlint | 1.86.0 | MIT |
| TS type-aware lint (TypeScript 7) | oxlint-tsgolint | 7.0.2003 | MIT |
| CSS lint (tokens only) | stylelint | 17.16.0 | MIT |
| Fallback formatter | @biomejs/biome | 2.5.15 | MIT/Apache-2.0 |
| Pattern rules (Rust + TS) | @ast-grep/cli | 0.45.3 | MIT |
| Unit tests (browser code) | vitest | 5.0.3 | MIT |
| Local ports | `tools/dev/ports.json` | — | — (47200–48099, a block of 100 for each work folder, strict; ADR-0023) |
| End-to-end tests | @playwright/test | 1.63.0 | Apache-2.0 |
| Accessibility checks | @axe-core/playwright | 4.13.0 | MPL-2.0 (test only, not shipped) |
| Git hooks | lefthook | 2.1.16 | MIT |
| Rust format / lint | rustfmt / clippy | with Rust 1.97.1 | MIT/Apache-2.0 |
| TOML format | taplo-cli | 0.10.0 | MIT |
| Markdown lint | rumdl | 0.2.78 | MIT |
| Spelling | typos-cli | 1.50.3 | MIT/Apache-2.0 |
| Link check | lychee | 0.24.2 | MIT/Apache-2.0 |
| Unused Rust dependencies | cargo-machete | 0.9.2 | MIT/Apache-2.0 |
| Rust test runner | cargo-nextest | 0.9.151 | MIT/Apache-2.0 |
| Secret scan | gitleaks | pinned in `tools/dev/tools.toml` | MIT |
| Licenses, bans, advisories | cargo-deny | 0.20.2 | MIT/Apache-2.0 |
| Third-party notices | cargo-about | 0.9.2 | MIT/Apache-2.0 |
| SBOM | cargo-cyclonedx / @cyclonedx/cyclonedx-npm | 0.5.9 / 6.0.1 | Apache-2.0 |
| Docs → HTML (`cargo xtask docs`) | pulldown-cmark | 0.13.6 | MIT |

## Considered and not chosen

| Option | Why not |
|--------|---------|
| tantivy (search engine) | A second index outside the database makes permission filtering harder; database full-text search is enough for the scale target (ADR-0016) |
| SeaORM | We need explicit SQL control for permission predicates; sea-query + sqlx gives that without an ORM layer |
| ESLint + typescript-eslint | typescript-eslint supports TypeScript only up to 6.0; oxlint with tsgolint is built on TypeScript 7 itself |
| Biome as main linter | Its type-aware rules use its own inference, not the TypeScript 7 compiler; kept as fallback formatter |
| Tailwind CSS | Utility classes make the "only tokens" rule harder to check; CSS Modules with token variables are simpler to enforce |
| Commercial Gantt/scheduler libraries | License cost and terms conflict with both distribution models; ours is built on shared primitives |
| elkjs, d3-force (graph layout) | The relation map is laid out by a component of our own in columns by steps away, so the same answer always gives the same picture ([ADR-0009](../adr/0009-frontend-stack.md), amendment 2026-11-24); elkjs's EPL-2.0 license is not on the allow list either |
