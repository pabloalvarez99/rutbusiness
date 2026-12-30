# Architecture decision record

This MIT-licensed prototype implements a local retail server with desktop, web, and Android clients. It does not complete authenticated submission to Chile’s tax authority or persist phone backups under the default configuration.

Numbers are stable because the code cites them. Missing numbers are commercial decisions that are not published.

## ADR-0002 · Offline license verification

- Status: accepted.
- Context: The local server must validate an installed license without internet access.
- Decision: Sign canonical JSON with Ed25519. The server implements offline verification against an embedded issuer public key.
- Trade-offs: The verifier depends on the issuer keys shipped with the binary. Revocation freshness depends on ADR-0006.

## ADR-0005 · Keep local operations and data accessible

- Status: accepted.
- Context: License failures must leave checkout, inventory, and access to local data available.
- Decision: Keep core operations independent of license status and provide local backups and open-format exports.
- Implementation: The server falls back to core access when a license is missing, invalid, expired, or revoked. Local backups and selected exports, including product CSV, are implemented.
- Trade-offs: Open-format export is per feature. There is no single CSV or JSON export of every table.

## ADR-0006 · Signed revocation lists

- Status: accepted.
- Context: Licenses may need to be revoked before expiry while servers continue to operate offline.
- Decision: Cache signed, versioned revocation lists locally and refresh them over HTTP when configured.
- Implementation: The refresh job fetches and verifies diffs in sequence. Snapshot import is available through the CLI.
- Trade-offs: Offline servers can miss new revocations. The refresh job does not automatically fetch snapshots to catch up.

## ADR-0007 · License signing key rotation

- Status: accepted.
- Context: A new signing key must coexist with keys used by unexpired licenses.
- Decision: Resolve `key_id` against an embedded trust store and map licenses without it to the legacy key.
- Implementation: The verifier supports multiple trust entries and rejects retired keys. The current binary embeds one entry.
- Trade-offs: Adding or retiring a trusted key requires a server release.

## ADR-0011 · Electronic tax documents in Rust

- Status: accepted.
- Context: Chilean electronic tax documents require XML generation, signing, authorized folios, and submission to the tax authority.
- Decision: Implement document handling in Rust and separate local generation from submission.
- Implementation: The server generates, stamps, signs, and exports XML. Send and status endpoints exist.
- Trade-offs: The project owns the XML and signing code. The seed-to-token authentication flow is missing, leaving authenticated submission incomplete.

## ADR-0012 · HTTP between the web and the local server

- Status: accepted.
- Context: A separate web application needs catalog and order exchange with the local server.
- Decision: Use HTTP for catalog pulls, outbound stock notifications, and inbound orders. Each side manages its own storage.
- Implementation: The server exposes opt-in catalog and order endpoints and an outbound stock webhook.
- Trade-offs: Each exchange requires its receiver to be reachable. Order ingestion is idempotent by external order ID and records an order without decrementing stock.

## ADR-0013 · Local stock authority and web reconciliation

- Status: accepted.
- Context: The web catalog needs current stock while checkout must continue through web outages.
- Decision: Keep the local server authoritative for stock. Push absolute quantities through HMAC-signed webhooks and reconcile by pulling the catalog.
- Implementation: Implemented stock hooks dispatch asynchronously with bounded retries. A catalog pull script is included.
- Trade-offs: Failed deliveries are dropped. There is no webhook coalescing, and the receiving side must schedule and apply reconciliation.

## ADR-0015 · Shared desktop and web client

- Status: accepted for desktop and web. Superseded by ADR-0021 for Android.
- Context: Desktop and browser clients need the same operator workflows against a configurable server.
- Decision: Share the TypeScript frontend between a Tauri 2 desktop shell and a progressive web app.
- Implementation: Both builds are defined. The web build maps Tauri invocations to HTTP calls.
- Trade-offs: The service worker caches the web shell and leaves API requests on the network. Server-backed workflows require connectivity to the server.

## ADR-0016 · Deterministic assistant and confirmed writes

- Status: accepted.
- Context: Local records need a natural-language interface with explicit approval for mutations.
- Decision: Parse a closed set of Spanish intents and reuse domain services. Require confirmation for allowlisted writes.
- Implementation: The API issues tenant-bound, expiring, single-use tokens and checks the caller’s role before execution.
- Trade-offs: Requests outside the intent set have limited coverage. Pending proposals are held in memory and are lost on restart.

## ADR-0017 · Optional model provider

- Status: accepted.
- Context: Model-assisted phrasing must remain optional for local queries.
- Decision: Let each tenant opt in with its own API key. Fall back to the deterministic answer on provider failure.
- Implementation: The Anthropic backend is wired for answer phrasing and defaults to off. Local model and managed proxy backends are absent.
- Trade-offs: Enabling it sends the question and the grounded answer, including any structured data, to the provider.

## ADR-0018 · Hosted multi-tenant web access

- Status: proposed.
- Context: Browser access without a local install requires a hosted server that can distinguish tenants.
- Decision: Reuse the Rust API with tenant-scoped access and propose public registration keyed by Chilean tax ID.
- Implementation: The server has tenant-scoped endpoints, configurable CORS, and authenticated service-to-service provisioning. Public tax-ID signup is absent.
- Trade-offs: A shared database makes tenant scoping an application responsibility and gives tenants a common storage failure domain.

## ADR-0021 · Native Android client

- Status: accepted.
- Context: Android needs a native UI while keeping domain rules on the Rust server.
- Decision: Use Jetpack Compose and Ktor over HTTP/JSON. Put reusable Kotlin code in multiplatform source sets.
- Implementation: The Android client implements this stack and targets API 23 and later.
- Trade-offs: Android has a separate UI to maintain. The shared modules have no iOS target.

## ADR-0022 · Assistant-first Android, Google sign-in, and client-side backup

- Status: accepted. Storage choice superseded by ADR-0024.
- Context: The Android client needs an assistant-first layout and a way to recover queued sales after device loss.
- Decision: Select the layout through a configuration pack, offer optional Google sign-in, and encrypt phone snapshots before upload with a user-held recovery key.
- Implementation: The layout, configurable Google token exchange, encryption, and client restore are implemented. The snapshot carries pending sales and device metadata.
- Trade-offs: A lost recovery key prevents decryption. The snapshot omits the catalog and customer credit records.

## ADR-0023 · Backup retention and recovery on a new device

- Status: accepted for quotas and recovery. The R2 storage choice is superseded by ADR-0024.
- Context: Phone recovery needs durable ciphertext and a retrieval path that works after the original session is lost.
- Decision: Store versioned envelopes through `BlobStore`, enforce quotas and retention, and allow retrieval with a recovery proof.
- Implementation: The S3-compatible backend, retention sweep, and proof-based recovery route are implemented. The default configuration stores no envelopes.
- Trade-offs: Recovery depends on a stored envelope and the recovery material. The server returns ciphertext for the client to decrypt.

## ADR-0024 · Require measurement before adding cloud infrastructure

- Status: accepted.
- Context: Adding a separate cloud service introduces another dependency to operate.
- Decision: Add cloud infrastructure only when a measurement shows it is needed. For phone backup, use the existing database behind `BlobStore`.
- Implementation: Backup storage defaults to off. The database blob backend is unimplemented.
- Trade-offs: The proposed database backend would put phone backups and server data in the same failure domain.
