# MSSQL + Axum example

A runnable wormx-juniper GraphQL server on Axum, backed by SQL Server with real
SQLx migrations.

The example:

- creates the `wormx_juniper_example` database if it does not exist,
- applies `migrations/` at startup via `sqlx::migrate!`,
- seeds demo users/todos on first run,
- generates entities with `wormx_juniper::entity!`,
- serves GraphiQL at `/` and GraphQL at `POST /graphql`,
- exposes `createUser`, `updateUser`, `deleteUser` mutations plus MSSQL
  capability-gated `updateUserLimited` / `deleteUserLimited` (`UPDATE TOP` /
  `DELETE TOP`).

## Run

Start the `mssql` service from `compose.dev.yaml`, then:

```bash
cargo run -p wormx-juniper-example-mssql
```

Open <http://localhost:8080/> for GraphiQL. The server listens on `0.0.0.0:8080`
by default; override with `BIND_ADDR`:

```bash
BIND_ADDR=127.0.0.1:3000 cargo run -p wormx-juniper-example-mssql
```

The default database URL assumes the dev-container network:

```text
mssql://sa:Password1!@mssql:1433/wormx_juniper_example?encrypt=on&trust_certificate=true
```

Override it with `MSSQL_URL`:

```bash
MSSQL_URL='mssql://sa:Password1!@mssql:1433/wormx_juniper_example?encrypt=on&trust_certificate=true' \
  cargo run -p wormx-juniper-example-mssql
```

## Endpoints

| Method | Path | Description |
|---|---|---|
| `GET` | `/` | GraphiQL UI |
| `POST` | `/graphql` | GraphQL JSON endpoint |
| `GET` | `/health` | `ok` |

Example request:

```bash
curl -s http://localhost:8080/graphql \
  -H 'content-type: application/json' \
  --data '{"query":"{ users(filter: { name: { startsWith: \"A\" } }, order: [{ field: name, direction: DESC }]) { nodes { id name email active appTodos { title completed } } totalCount } }"}'
```

## Migrations

Migrations run at application startup. To run them manually with the SQL Server
SQLx CLI:

```bash
export DATABASE_URL='mssql://sa:Password1!@mssql:1433/wormx_juniper_example?encrypt=on&trust_certificate=true'
sqlx-mssql database create
sqlx-mssql migrate run --source examples/mssql/migrations
```

## Offline schema cache

A prepared `.wormx/` cache is committed so builds do not need a live database.
After changing migrations/schema, refresh it while the database is reachable
and migrated:

```bash
WORMX_JUNIPER_EXAMPLE_PREPARE=1 \
  cargo check -p wormx-juniper-example-mssql
```

`build.rs` only enables `WORMX_PREPARE=1` when `WORMX_JUNIPER_EXAMPLE_PREPARE`
is set; normal builds use the committed `.wormx/` cache.
