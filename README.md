# wormx-juniper

Automatic GraphQL entities for [`wormx`](https://github.com/strawberyy-coconut/wormx) on
[`juniper`](https://juniper.graphql.rs/).

The integration is deliberately **dialect-agnostic**: the runtime crates depend on
`wormx-core` and `juniper`, never on a database driver or driver-specific feature. Generated
code is generic over `wormx_core::Dialect`; capability-specific resolvers are gated with
`wormx_core::Supports*` marker traits at the type level (no runtime capability flags).

## Usage

Add `wormx`, a wormx driver, `juniper`, and `wormx-juniper` to your application. The row type
comes from `wormx::table!`, with `JuniperEntity` added to its derives (or use the
`wormx_juniper::entity!` convenience wrapper):

```rust
wormx::table! {
    "public.users" as User {
        derives(Debug, Clone, wormx_juniper::JuniperEntity),
    }
}

// Or, forwarding the same options to wormx::table! and adding the derive:
wormx_juniper::entity! {
    "public.users" as User {
        relations(outgoing),
    }
}
```

For every annotated entity this generates:

- `UserGraphql<D>` — a Juniper object wrapping `User`, with scalar columns and async relation
  resolvers (`todos`, `user`, …) using the generated wormx relation accessors.
- `UserFilter` — HotChocolate-style nested filter input (`eq`, `ne`, `gt`, `in`, `contains`,
  `startsWith`, `isNull`, recursive `and`/`or`/`not`) with `to_expr::<D>() -> Option<Expr<bool, D>>`.
- `UserOrderField` / `UserOrder` — typed ordering mapped to `Order<D>` via a compiled match on
  columns; no raw column strings from user input.
- `UserConnection<D>` — `nodes`, `totalCount`, `hasNextPage`.
- `CreateUserInput`, `UpdateUserInput` — generated from column metadata and field types.
- `UserRepository<D>` — generic query helpers:
  - `find`, `list`, `count`, `connection` (available for every dialect)
  - `create`, `update`, `delete` gated by `D: SupportsReturning`
  - `upsert` gated by `D: SupportsUpsert + SupportsReturning`
  - `update_limited` gated by `D: SupportsUpdateLimit + SupportsReturning`
  - `delete_limited` gated by `D: SupportsDeleteLimit + SupportsReturning`

A repository handle is `wormx_juniper::Context<D>`:

```rust
use juniper::{FieldError, RootNode, EmptySubscription, graphql_object};
use wormx::Db;
use wormx_juniper::{BigInt, Context};

let db = Db::new(pool, MyDialect);
let ctx = Context::new(db);

struct Query;

#[graphql_object(context = Context<MyDialect>)]
impl Query {
    async fn users(
        ctx: &Context<MyDialect>,
        filter: Option<UserFilter>,
        order: Option<Vec<UserOrder>>,
        first: Option<i32>,
        offset: Option<i32>,
    ) -> Result<UserConnection<MyDialect>, FieldError> {
        UserRepository::connection(ctx.db(), filter, order, first, offset)
            .await
            .map_err(|e| FieldError::from(e.to_string()))
    }
}
```

GraphQL's built-in `Int` is 32-bit, so `i64` columns use `wormx_juniper::BigInt`, which
serializes as a string to preserve the full 64-bit range.

## Filter/order GraphQL shape

```graphql
query {
  users(
    filter: {
      and: [
        { name: { contains: "a" } }
        { active: { eq: true } }
        { or: [{ email: { isNull: true } }, { name: { startsWith: "A" } }] }
      ]
    }
    order: [{ field: name, direction: DESC }]
    first: 20
    offset: 0
  ) {
    nodes { id name email active todos { title completed } }
    totalCount
    hasNextPage
  }
}
```

All filter values are bound through wormx's `IntoExpr`/`BindValue` machinery; column and order
names are selected by generated Rust code, never interpolated from GraphQL input.

## Supported column mappings

| Rust / SQL type | GraphQL scalar | Filter type |
|---|---|---|
| `String` / text | `String` | `StringFilter` |
| `i64` / bigint | `BigInt` | `BigIntFilter` |
| `i32` / integer | `Int` | `IntFilter` |
| `f64` / real | `Float` | `FloatFilter` |
| `bool` / boolean | `Boolean` | `BoolFilter` |
| `Option<T>` | nullable `T` | same filter on inner type |

Other Rust types are used directly as GraphQL output scalars if they implement `GraphQLType`,
but currently do not have a generated filter input type. Custom scalar/filter mapping is an
explicit next step.

## Design and limitations

- The macro works from the **generated wormx row struct**, not the schema cache, so
  `wormx-juniper-macros` has no database driver dependency and reuses whatever drivers the
  application enabled in `wormx::table!`. It reads column metadata (primary key/default/
  identity/generated flags) from the doc comments wormx emits on row fields.
- Relations resolve from preloaded `Deferred` values when an include was used, and otherwise
  fall back to a query through the relation accessor. Request-scoped batching and
  selection-driven include planning are not implemented yet.
- Queries fetch full rows (`SELECT *`); selection-driven column projection is not implemented
  yet.
- Update inputs are `Option<T>` for each column (omitted = unchanged). Explicit `null` updates
  for nullable columns and nested relation filters are future work.
- Capability-gated resolver impls are additive: mounting an unsupported one in a concrete
  schema fails at compile time with a missing `Supports*` bound.
- The test suite lives in `tests/sqlite-fixture` and uses SQLite only as a dev-dependency to
  exercise the real wormx prepare/cache flow and execute GraphQL end to end.
- `examples/mssql` is a complete SQL Server example with SQLx migrations, a committed `.wormx/`
  cache, GraphQL queries/mutations, and MSSQL-specific capability-gated update/delete limits.
  Run it with `cargo run -p wormx-juniper-example-mssql` (see the example README).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
