# Copilot instructions

## Build, test, and lint

- Copy `.env.example` to `.env` and set `API_PORT` and `DATABASE_URL` before running the server. PowerShell: `Copy-Item .env.example .env`; POSIX: `cp .env.example .env`. Keep credentials in `.env`, never in source control.
- `cargo run` starts the API; the application initializes the database and applies its embedded SQLite migrations at startup.
- `cargo check` checks compilation.
- `cargo fmt --check` checks formatting.
- `cargo clippy` runs the project lints.
- `cargo test` runs unit and integration tests.
- `cargo test --test auth_test` or `cargo test --test products_api_test` runs one integration-test target.
- Run one test by name, for example: `cargo test --test products_api_test products_full_crud_lifecycle -- --exact` or `cargo test password_hash_is_argon2id_phc_string`.
- `sqlx migrate run --source ./migrations/sqlite` applies the SQLite migrations with the SQLx CLI when needed.

The API health endpoint is `GET /api/v1/health`. Integration tests create an in-memory SQLite pool and apply the same SQLite migration; they do not need a running server or external database.

## Architecture

This is an Actix-web REST API organized by feature and layered within each feature. `main.rs` loads configuration, creates the database pool once, applies migrations, and shares the pool with workers. `app.rs` configures the health endpoint, feature routes, JSON error handling, and the JSON 404 fallback.

Each feature owns its routes, handlers, services, and repositories. Routes are registered from `features::configure`; handlers extract Actix request data and call services; services implement feature behavior; repositories contain SQLx operations. Authentication is implemented in `features/auth`, and `middleware/auth_guard.rs` extracts and validates bearer tokens as `AuthUser`. Products CRUD is implemented in `features/products`.

Shared response envelopes and `AppError` response mapping live in `common`. Expected API errors, malformed JSON, and unknown routes use the JSON error envelope; preserve that contract when adding endpoints.

`config/db.rs` currently defines `DbPool` as `sqlx::SqlitePool`, enables SQLite foreign keys, and embeds migrations from `migrations/sqlite`. A PostgreSQL schema exists under `migrations/postgres`, but the runtime is not yet configured to use it: changing only `DATABASE_URL` is not sufficient to switch backends.

The startup/request flow is: `main.rs` loads `Config` and initializes `DbPool` -> `app.rs` registers feature scopes and shared error handling -> handler extracts `DbPool`, JSON, path parameters, or `AuthUser` -> service creates IDs/timestamps and calls repository functions -> repository executes SQLx queries.

## Repository conventions

- Keep feature-specific code in its feature module. Keep HTTP extraction/response concerns in handlers, business behavior in services, and SQL operations in repositories. Reuse shared error, response, pagination, and JWT types in `common`.
- Pass the shared `DbPool` abstraction through application layers; do not hardcode a concrete SQLx pool type outside `config/db.rs`.
- Keep SQL portable between SQLite and PostgreSQL: bind values with `$1`, `$2`, etc.; avoid SQLite-only `?` placeholders and dialect-specific constructs. Generate IDs and timestamps in Rust rather than in SQL. Use paired schema changes in both migration directories for every table or column change.
- SQLite connections must retain `.foreign_keys(true)` so foreign-key constraints and cascades work in development and tests.
- Validate incoming JSON DTOs in handlers with `validator::Validate`, and propagate application errors with `Result`/`?`; do not add `.unwrap()` or `.expect()` to handlers, services, repositories, or request extractors.
- Protect private routes with `AuthUser`; it supplies the authenticated UUID in `AuthUser.sub`. JWT creation and validation read `JWT_SECRET` and use the token lifetime in `common/jwt.rs`; startup configuration requires a secret of at least 32 characters.
- Product operations must enforce ownership in repository queries as well as requiring authentication. For list/get/update/delete changes, scope SQL by `user_id`; the current `update_product` and `delete_product` service methods receive `_user_id` but do not yet pass it into repository queries.
- In SQLx insert/update statements that need a decoded row, prefer `RETURNING` and `fetch_one`/`fetch_optional`; use `execute()` and `rows_affected()` for delete operations.
- Keep credentials and local database state out of commits (`.env` and `data/*.db*` are ignored); use `.env.example` for environment-variable names and safe defaults.
