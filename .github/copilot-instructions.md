# Copilot instructions

## Build, test, and lint

- Copy `.env.example` to `.env` and set `JWT_SECRET` (at least 32 characters). PowerShell: `Copy-Item .env.example .env`; POSIX: `cp .env.example .env`. Keep credentials in `.env`, never in source control.
- `cargo run` starts the API; the application initializes the database and applies its embedded SQLite migrations at startup.
- `cargo check` checks compilation.
- `cargo fmt --check` checks formatting.
- `cargo clippy --all-targets` runs the project lints.
- `cargo test` runs unit and integration tests (in-memory SQLite, no external services).
- `cargo test --test auth_test`, `--test products_api_test`, `--test security_test` or `--test rate_limit_test` runs one integration-test target.
- Run one test by name, for example: `cargo test --test products_api_test products_full_crud_lifecycle -- --exact`.
- `sqlx migrate run --source ./migrations/sqlite` applies the SQLite migrations with the SQLx CLI when needed.

The API health endpoints are `GET /api/v1/health` and `GET /api/v1/ready`. Integration tests create an in-memory SQLite pool, apply the same SQLite migrations, build `AppState` and mount the production middleware (`SecurityHeaders`).

## Architecture

This is an Actix-web REST API organized by feature and layered within each feature. `main.rs` loads `Config`, creates the database pool once, applies migrations, builds `AppState` (pool + `Arc<Config>`), and shares it with the workers. `app.rs` configures the health endpoints, extractor error handlers, feature routes, the JSON 404 fallback and the JSON 405 fallback.

Each feature owns its routes, handlers, services, and repositories. Routes are registered from `features::configure` using `web::resource(...)` plus `default_service` so unsupported methods return the JSON envelope. Handlers extract `web::Data<AppState>`, `AuthUser`/`AdminUser`, JSON, path and query data, then call services. Services normalize input, generate IDs/timestamps, and call repositories. Authentication lives in `features/auth`; `middleware/auth_guard.rs` extracts and validates bearer tokens.

Shared response envelopes and `AppError` response mapping live in `common`. Expected errors, malformed JSON, invalid query/path parameters, unknown routes and unsupported methods all use the JSON error envelope; preserve that contract when adding endpoints. Authentication failures must stay `401` with `WWW-Authenticate: Bearer`; rate limits must stay `429` with `Retry-After`.

`config/db.rs` defines `DbPool` as `sqlx::SqlitePool`, enables SQLite foreign keys, and embeds migrations from `migrations/sqlite`. A PostgreSQL schema exists under `migrations/postgres`, but the runtime is not yet configured to use it: changing only `DATABASE_URL` is not sufficient, because `init_db`, `run_migrations` and several type mappings are SQLite-specific.

## Repository conventions

- Keep feature-specific code in its feature module. Keep HTTP extraction/response concerns in handlers, business behavior in services, and SQL operations in repositories. Reuse shared error, response, pagination, JWT, hashing and state types in `common`/`config`.
- Pass the shared `DbPool` through application layers; do not hardcode a concrete SQLx pool type outside `config/db.rs`.
- Keep SQL portable between SQLite and PostgreSQL: bind values with `$1`, `$2`, etc.; avoid SQLite-only `?` placeholders and dialect-specific constructs. Generate IDs and timestamps in Rust rather than in SQL. Use paired schema changes in both migration directories for every table or column change.
- SQLite connections must retain `.foreign_keys(true)` so foreign-key constraints and cascades work in development and tests.
- Validate incoming JSON DTOs in handlers with `validator::Validate`; normalize (trim/lowercase) before validating where the normalized value is what you store. Propagate application errors with `Result`/`?`; do not add `.unwrap()` or `.expect()` to handlers, services, repositories, or request extractors.
- Protect private routes with `AuthUser`; it supplies the authenticated `Uuid` in `AuthUser.sub`. Admin routes use `AdminUser`, which re-reads the role from the database so demotions apply immediately.
- Access tokens are HS256 and issuer-checked; refresh tokens are opaque, stored only as SHA-256 hashes, and rotated on every `/auth/refresh`. Never store or log raw refresh tokens.
- Product operations must enforce ownership in repository queries as well as requiring authentication. Scope list/get/update/delete SQL by `user_id`; updates are partial (`UpdateProductRequest`) and must not reset unspecified columns.
- In SQLx insert/update statements that need a decoded row, prefer `RETURNING` and `fetch_one`/`fetch_optional`; use `execute()` and `rows_affected()` for delete operations. Use `ON CONFLICT DO NOTHING` for idempotency inserts.
- Read configuration from `AppState.config`; never read process environment variables per request.
- Keep credentials and local database state out of commits (`.env` and `data/*.db*` are ignored); use `.env.example` for environment-variable names and safe defaults.
