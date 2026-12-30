# Contributing

Thanks for helping. Report security problems privately, as described in
[`SECURITY.md`](./SECURITY.md), not in a public issue.

## Setup

- Rust: the version pinned in `rust-toolchain.toml` (MSRV 1.85).
- Node.js 22 or newer for `client/`. Tauri 2 prerequisites for the desktop window.
- JDK 21 and Android SDK 36 for `client-android/`.

`./scripts/demo.sh` starts the server and web client with sample data.

The embedded database locks `PHARMA__DB__PATH` to one process, so stop
`pharma-api` before running `pharma` CLI commands on the same data. The server
refuses to start with an empty or example JWT secret; for local development only,
set `PHARMA_ALLOW_INSECURE_JWT=1`.

## Checks

Run the ones for what you changed.

```bash
# Rust
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Web and desktop client (client/)
npm ci && npm test && npm run build && npm run build:web
npm run e2e

# Android (client-android/)
./gradlew testDebugUnitTest assembleDebug
```

`client/src-tauri` is its own Cargo workspace; run `cargo` there for changes to it.

## Rules

- The tenant comes from the authenticated token or API key, never from the request
  body or URL. New domain tables carry `tenant` and index it.
- Bind query values (`.bind`); do not format them into SurrealQL.
- Money is `rust_decimal::Decimal` and travels as a string.
- Sales and stock changes are all or nothing and honor `Idempotency-Key`.
- Features for one kind of business go through `crates/domain/src/rubro.rs`.
- The core works without internet. External integrations are off by default.
- API errors use `{ "error": { "code", "message" } }`; `code` is stable and
  `message` is plain Spanish for the operator.
- Migrations are append-only. Never edit or rename an existing file.
- Do not edit the generated Android API client; regenerate it with
  `client-android/scripts/generate-api-client.ps1`.
- No secrets, real customer data or personal paths in code, tests or docs.

## Commits

Short, imperative subject that says what changes and why. One concern per branch,
with a test for each bug fix or domain rule.

Contributions are licensed under the [MIT License](./LICENSE).
