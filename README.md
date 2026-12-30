# RutBusiness

RutBusiness is an offline-first point-of-sale and inventory system for Chilean microbusinesses.

This is a prototype. It does not submit electronic tax documents to Chile’s Servicio de Impuestos Internos (SII).

It is designed for market stalls and small shops with intermittent internet and older phones. A shop can run the server on its local network. The Android client targets Android 6.0 and can record cash sales when it loses contact with the server.

[![CI](https://github.com/pabloalvarez99/rutbusiness/actions/workflows/ci.yml/badge.svg)](https://github.com/pabloalvarez99/rutbusiness/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

```mermaid
flowchart LR
    Android["Android · Compose"] --> API
    Web["Browser · Vite"] --> API
    Desktop["Desktop · Tauri"] --> API
    API["Axum API · /api/v1"] --> Domain["Sales, inventory and cash"]
    Domain --> DB[("Embedded SurrealKV")]
```

## Design decisions

- Embed SurrealKV in the Rust server so a shop can run the API and storage in one process. The data directory is locked to one process at a time, so CLI commands that open it require stopping the server.
- Integrate storefronts over HTTP. Catalog reads and order intake are opt-in. Integrators must configure credentials and track changes to the API payloads. [ADR-0012](docs/adr/README.md#adr-0012--http-between-the-web-and-the-local-server)
- Send stock updates asynchronously so checkout can finish while a storefront is unreachable. Delivery is best effort. The server drops an update when retries are exhausted, so displayed stock can go stale. [ADR-0013](docs/adr/README.md#adr-0013--local-stock-authority-and-web-reconciliation)
- Build Android in Kotlin and Jetpack Compose while sharing the TypeScript UI between browser and desktop. This keeps the Android UI native and leaves two UI codebases to maintain. [ADR-0021](docs/adr/README.md#adr-0021--native-android-client)
- Generate and sign Chilean electronic tax document XML in Rust. The project owns the document formats and signing code, and operators supply a digital certificate and authorized folio ranges (CAF). [ADR-0011](docs/adr/README.md#adr-0011--electronic-tax-documents-in-rust)

The full record is in [docs/adr](docs/adr/README.md).

## Try it

The demo needs Bash, standard Unix utilities, `curl`, Rust 1.95.0, and Node.js 22 or later with npm. The first run downloads any missing dependencies.

```sh
./scripts/demo.sh
```

The script builds the API and CLI, seeds a fictional market stall in a temporary SurrealKV database, and starts the API on `127.0.0.1:18080`. Vite serves the web client at `http://127.0.0.1:4173` and proxies API requests. Open that URL and sign in with the credentials printed by the script. `Ctrl+C` stops both processes and removes the temporary data.

Set `DEMO_PORT` or `DEMO_API_PORT` to change the ports. Run `DEMO_PROBAR=1 ./scripts/demo.sh` to check startup and exit.

## Development and tests

Start the API from the repository root. This example uses Bash and OpenSSL.

```sh
export PHARMA__JWT__SECRET="$(openssl rand -hex 32)"
PHARMA__BIND=127.0.0.1:8080 cargo run -p api
```

Open `http://127.0.0.1:8080/app` for the built-in web UI or `/docs` for the API reference. On an empty database, `POST /api/v1/setup` creates the first business and owner. See the [API reference](docs/api/README.md) and [configuration defaults](config/default.toml).

| Area | Commands |
| --- | --- |
| Rust, from the repository root | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` |
| Web, from `client/` | `npm ci`, then `npm test` or `npm run build:web` |
| API end-to-end, from `client/` | `npm run e2e` starts a real API process against a temporary database. See the [test harness](client/e2e/README.md). |
| Android, from `client-android/` | `./gradlew testDebugUnitTest assembleDebug`. CI uses JDK 21, Android SDK 36, and the NDK pinned in Gradle. See the [Android README](client-android/README.md). |

## Repository map

The `pharma-*` identifiers and `pharma` CLI retain the project’s historical name.

| Path | Contents |
| --- | --- |
| [`crates/api/`](crates/api/) and [`crates/domain/`](crates/domain/) | Axum routes and business rules for sales, stock, purchasing, and cash sessions |
| [`crates/db/`](crates/db/) and [`migrations/`](migrations/) | Storage access and embedded SurrealQL migrations |
| [`crates/dte/`](crates/dte/) | Tax document XML generation, signing, and folio allocation |
| [`crates/cli/`](crates/cli/) | Local administration, migrations, and demo data |
| [`client/`](client/) | TypeScript web client and Tauri desktop shell |
| [`client-android/`](client-android/) | Compose app and Kotlin Multiplatform core |
| [`installer/`](installer/) and [`deploy/nube/`](deploy/nube/) | Windows packaging and Linux service configuration |

## Security

The API uses signed JWTs for sessions and Argon2id for password hashing. Public catalog and order endpoints are disabled by default. See [SECURITY.md](SECURITY.md) for private vulnerability reporting and deployment guidance.

## Known limitations

- SII submission is missing seed-and-token authentication. The Rust code can generate and sign XML locally.
- Android’s offline checkout accepts cash only. Queued sales stay on disk when the app closes and resume when the app is reopened and can reach the server.

## License

RutBusiness source code is [MIT](LICENSE). The embedded SurrealDB dependency is distributed under the Business Source License 1.1. Its Additional Use Grant forbids offering it as a database service, and each version changes to Apache-2.0 on its Change Date. See [NOTICE](NOTICE).
