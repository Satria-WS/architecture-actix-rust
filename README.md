# architecture-actix-rust

A Rust REST API using Actix-web 4 with a feature-based 3-layer architecture: DTOs → services → repositories, with a portable `DbPool` abstraction.

## Stack

Rust, Actix-web 4, SQLx (SQLite in development, PostgreSQL/NeonDB in production), JWT (access + rotating refresh tokens), Argon2, validator, tracing.

## Architecture

```
src/
├── main.rs                  entry point: config, pool, migrations, server
├── app.rs                   middleware, extractor error handlers, health/ready, 404/405
├── config/
│   ├── env.rs               validated Config (typed, no per-request env reads)
│   ├── db.rs                DbPool alias + init_db + migrations
│   └── state.rs             AppState (pool + Arc<Config>) shared via web::Data
├── common/
│   ├── error.rs             AppError → JSON envelope, 401/429 headers, 5xx logging
│   ├── jwt.rs               access-token encode/decode (HS256, issuer-checked)
│   ├── hashing.rs           SHA-256 hex (idempotency fingerprints, refresh hashes)
│   └── pagination.rs        ?page=&limit= with validation
├── middleware/
│   ├── auth_guard.rs        AuthUser / AdminUser extractors (Uuid sub, DB role check)
│   ├── rate_limit.rs        per-IP sliding window, configurable, Retry-After
│   └── security_headers.rs  request-id + nosniff/frame-options/referrer/no-store
└── features/
    ├── auth/                register, login, refresh, logout, me
    └── products/            CRUD, search, sort, pagination, idempotency, audit log
```

## Getting started

```bash
cp .env.example .env          # set JWT_SECRET (>= 32 chars)
cargo run                     # applies embedded SQLite migrations on startup
cargo test                    # 55 tests, in-memory SQLite, no external services
cargo clippy --all-targets
cargo fmt --check
```

## API

All responses use one envelope:

```json
{ "success": true, "message": "...", "data": { } }
{ "success": false, "message": "...", "errors": "..." }
```

| Method | Endpoint | Auth | Description |
|--------|----------|------|-------------|
| GET | `/api/v1/health` | No | Liveness |
| GET | `/api/v1/ready` | No | Readiness (checks the database) |
| POST | `/api/v1/auth/register` | No | Create a user; returns access + refresh token |
| POST | `/api/v1/auth/login` | No | Authenticate; returns access + refresh token |
| POST | `/api/v1/auth/refresh` | No | Rotate a refresh token into a new session |
| POST | `/api/v1/auth/logout` | No | Revoke a refresh token (204) |
| GET | `/api/v1/auth/me` | Yes | Current user profile |
| GET | `/api/v1/products` | Yes | List (`?page=&limit=&search=&status=&sort=`) |
| POST | `/api/v1/products` | Yes | Create (optional `Idempotency-Key`) |
| GET | `/api/v1/products/{id}` | Yes | Read one |
| PUT | `/api/v1/products/{id}` | Yes | Partial update (name, price, description, status) |
| DELETE | `/api/v1/products/{id}` | Yes | Delete (204) |
| DELETE | `/api/v1/admin/products/{id}` | Admin | Delete any product |

Sort keys: `newest` (default), `oldest`, `name`, `name_desc`, `price`, `price_desc`.
Statuses: `active`, `archived`, `draft`. Unknown values return `400`.

### Authentication

- Access tokens: HS256, 1 hour by default (`ACCESS_TOKEN_TTL_SECS`), issuer-checked.
- Refresh tokens: 256-bit opaque values, stored only as SHA-256 hashes, rotated on every use, revoked on logout.
- Admin routes re-read the role from the database, so a demotion applies immediately.
- Authorization header scheme is case-insensitive; wrong credentials return `401` + `WWW-Authenticate: Bearer`.

### Error contract

Every error — malformed JSON, invalid query parameter, bad UUID, wrong method, unknown route — returns the JSON envelope with a correct status (`400`, `401`, `403`, `404`, `405`, `409`, `413`, `429`, `500`). `429` responses carry `Retry-After`.

## Database abstraction

```rust
// src/config/db.rs
pub type DbPool = sqlx::SqlitePool;
```

SQL is dialect-neutral (`$1` placeholders, `LOWER(col) LIKE LOWER($1)`, `RETURNING`, `ON CONFLICT`) and IDs/timestamps are generated in Rust.

**PostgreSQL status:** the runtime is SQLite-only today. Switching to NeonDB still requires a `PgPool` branch in `init_db`, pointing `run_migrations` at `migrations/postgres`, and reconciling three type mappings (`products.price NUMERIC` vs `f64`, `idempotency_keys.status_code INTEGER` vs `i64`, and `SELECT 1` vs `INT4`). Do not assume a one-line swap; see the migration checklist before deploying.

## Notes

- SQLite uses a 5-connection pool; enable WAL for heavier write concurrency.
- The rate limiter is per-process and per-IP. Behind a proxy, configure forwarded headers.
- Product create + audit log are separate statements; use a transaction if you need strict atomicity.

## License

MIT
