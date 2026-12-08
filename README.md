# architecture-actix-rust

A Rust REST API using Actix-web 4 with a feature-based 3-layer architecture, designed for zero-friction migration from SQLite development to NeonDB (PostgreSQL) production.

## Architecture

- **Feature-based + 3-Layer Design**: DTOs → Services → Repositories
- **Database Abstraction**: Single `DbPool` type in `src/config/db.rs` controls the entire switch between SQLite and Postgres
- **Tech Stack**: Rust, Actix-web 4, SQLx, JWT, Argon2, validator, tracing

## Roadmap

See [architecture-actix-rust.txt](./architecture-actix-rust.txt) for complete Phase 1-5 implementation plan.

### Phase 1: Project Setup & SQLite Core Plumbing ✅
- [x] Cargo project initialization with all dependencies
- [x] Directory structure (data/, migrations/sqlite/, src/ features/)
- [x] Database abstraction layer (`src/config/db.rs`)
- [x] Initial migration files (`migrations/*/0001_create_tables.sql`)
- [x] Error handling & API response wrappers
- [x] Authentication feature module with JWT tokens

### Phase 2: Actix Web Integration
### Phase 3: Full Auth + Products Features
### Phase 4: Dockerization & Deployment (Local)
### Phase 5: NeonDB Migration (Zero-code-change)

## Getting Started

```bash
# Run development server
cargo run

# Test API endpoints with curl
curl http://127.0.0.1:8080/api/v1/auth/register \
  -H "Content-Type: application/json" \
  -d '{"name":"John Doe","email":"john@example.com","password":"SecurePass123"}'

# Protected endpoint requires JWT token in Authorization header
curl http://127.0.0.1:8080/api/v1/auth/me \
  -H "Authorization: Bearer YOUR_JWT_TOKEN"
```

## API Endpoints

| Method | Endpoint | Auth Required | Description |
|--------|----------|---------------|-------------|
| POST | /api/v1/auth/register | No | Create new user with JWT token |
| POST | /api/v1/auth/login | No | Authenticate user, get JWT token |
| GET | /api/v1/auth/me | Yes | Get authenticated user profile |
| GET | /api/v1/products/list | Optional | List all products (supports pagination) |
| POST | /api/v1/products/ | Optional | Create new product |

## Database Abstraction

The key migration strategy is controlled by `src/config/db.rs`:

```rust
// Development (SQLite)
pub type DbPool = sqlx::SqlitePool;

// Production (NeonDB/Postgres) - Phase 5
// pub type DbPool = sqlx::PgPool;  // Change this ONE line only!
```

## License

MIT
