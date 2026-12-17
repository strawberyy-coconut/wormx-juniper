wormx::table! {
    "users" {
        derives(Debug, Clone, wormx_juniper::JuniperEntity),
    }
}

wormx::table! {
    "todos" {
        derives(Debug, Clone, wormx_juniper::JuniperEntity),
    }
}

wormx_juniper::entity! {
    "tags" {
        relations(none),
    }
}

pub mod graphql_api {
    use juniper::{EmptySubscription, FieldError, RootNode, graphql_object};
    use wormx::SqliteDialect;
    use wormx_juniper::{BigInt, Context};

    use crate::{
        CreateUsersInput, TodosConnection, TodosFilter, TodosGraphql, TodosOrder, TodosRepository,
        UpdateUsersInput, UsersConnection, UsersFilter, UsersGraphql, UsersOrder, UsersRepository,
    };

    pub struct Query;

    fn err<E: std::fmt::Display>(error: E) -> FieldError {
        FieldError::from(error.to_string())
    }

    #[graphql_object(context = Context<SqliteDialect>)]
    impl Query {
        async fn user(
            ctx: &Context<SqliteDialect>,
            id: BigInt,
        ) -> Result<Option<UsersGraphql<SqliteDialect>>, FieldError> {
            Ok(UsersRepository::find(ctx.db(), id.0)
                .await
                .map_err(err)?
                .map(UsersGraphql::new))
        }

        async fn users(
            ctx: &Context<SqliteDialect>,
            filter: Option<UsersFilter>,
            order: Option<Vec<UsersOrder>>,
            first: Option<i32>,
            offset: Option<i32>,
        ) -> Result<UsersConnection<SqliteDialect>, FieldError> {
            UsersRepository::connection(ctx.db(), filter, order, first, offset)
                .await
                .map_err(err)
        }

        async fn todo(
            ctx: &Context<SqliteDialect>,
            id: BigInt,
        ) -> Result<Option<TodosGraphql<SqliteDialect>>, FieldError> {
            Ok(TodosRepository::find(ctx.db(), id.0)
                .await
                .map_err(err)?
                .map(TodosGraphql::new))
        }

        async fn todos(
            ctx: &Context<SqliteDialect>,
            filter: Option<TodosFilter>,
            order: Option<Vec<TodosOrder>>,
            first: Option<i32>,
            offset: Option<i32>,
        ) -> Result<TodosConnection<SqliteDialect>, FieldError> {
            TodosRepository::connection(ctx.db(), filter, order, first, offset)
                .await
                .map_err(err)
        }
    }

    pub struct Mutation;

    #[graphql_object(context = Context<SqliteDialect>)]
    impl Mutation {
        async fn create_user(
            ctx: &Context<SqliteDialect>,
            input: CreateUsersInput,
        ) -> Result<UsersGraphql<SqliteDialect>, FieldError> {
            Ok(UsersGraphql::new(
                UsersRepository::create(ctx.db(), input)
                    .await
                    .map_err(err)?,
            ))
        }

        async fn upsert_user(
            ctx: &Context<SqliteDialect>,
            input: CreateUsersInput,
        ) -> Result<UsersGraphql<SqliteDialect>, FieldError> {
            Ok(UsersGraphql::new(
                UsersRepository::upsert(ctx.db(), input)
                    .await
                    .map_err(err)?,
            ))
        }

        async fn update_user(
            ctx: &Context<SqliteDialect>,
            id: BigInt,
            input: UpdateUsersInput,
        ) -> Result<Option<UsersGraphql<SqliteDialect>>, FieldError> {
            let rows = UsersRepository::update(ctx.db(), id.0, input)
                .await
                .map_err(err)?;
            Ok(rows.into_iter().next().map(UsersGraphql::new))
        }

        async fn delete_user(
            ctx: &Context<SqliteDialect>,
            id: BigInt,
        ) -> Result<Vec<UsersGraphql<SqliteDialect>>, FieldError> {
            Ok(UsersRepository::delete(ctx.db(), id.0)
                .await
                .map_err(err)?
                .into_iter()
                .map(UsersGraphql::new)
                .collect())
        }
    }

    pub type Schema = RootNode<Query, Mutation, EmptySubscription<Context<SqliteDialect>>>;

    pub fn schema() -> Schema {
        Schema::new(Query, Mutation, EmptySubscription::new())
    }
}

#[cfg(test)]
mod tests {
    use juniper::{Variables, execute};
    use wormx_juniper::Context;

    use crate::{UsersFilter, UsersRepository};

    use super::graphql_api::schema;

    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    async fn run(query: &str) -> String {
        use std::sync::atomic::Ordering;

        let source = env!("DATABASE_URL")
            .strip_prefix("sqlite://")
            .expect("sqlite url");
        let unique = format!(
            "wormx-juniper-test-{}-{}.db",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let path = std::env::temp_dir().join(unique);
        std::fs::copy(source, &path).expect("copy fixture db");
        let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
            .await
            .expect("connect fixture db");
        let db = wormx::Db::new(pool, wormx::SqliteDialect);
        let ctx = Context::new(db);
        let schema = schema();
        let (value, errors) = execute(query, None, &schema, &Variables::new(), &ctx)
            .await
            .expect("execute graphql");
        let _ = std::fs::remove_file(&path);
        assert!(errors.is_empty(), "graphql errors: {errors:?}");
        value.to_string().replace(": ", ":")
    }

    async fn run_many(queries: &[&str]) -> Vec<String> {
        use std::sync::atomic::Ordering;

        let source = env!("DATABASE_URL")
            .strip_prefix("sqlite://")
            .expect("sqlite url");
        let unique = format!(
            "wormx-juniper-test-{}-{}.db",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let path = std::env::temp_dir().join(unique);
        std::fs::copy(source, &path).expect("copy fixture db");
        let pool = sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
            .await
            .expect("connect fixture db");
        let db = wormx::Db::new(pool, wormx::SqliteDialect);
        let ctx = Context::new(db);
        let schema = schema();
        let mut out = Vec::new();
        for query in queries {
            let (value, errors) = execute(query, None, &schema, &Variables::new(), &ctx)
                .await
                .expect("execute graphql");
            assert!(errors.is_empty(), "graphql errors: {errors:?}");
            out.push(value.to_string().replace(": ", ":"));
        }
        let _ = std::fs::remove_file(&path);
        out
    }

    #[tokio::test]
    async fn queries_entities_and_relations() {
        let result = run("{ users(order: [{ field: name, direction: DESC }]) { nodes { id name email active todos { title completed } } totalCount hasNextPage } }").await;
        println!("{result}");
        assert!(result.contains("\"name\":\"Bob\""), "{result}");
        assert!(result.contains("\"name\":\"Ada\""), "{result}");
        assert!(result.contains("Design the schema"), "{result}");
        assert!(result.contains("\"totalCount\":\"2\""), "{result}");
        assert!(result.contains("\"email\":null"), "{result}");
        let todo_result = run("{ todos(first: 1) { nodes { title user { name } } } }").await;
        println!("{todo_result}");
        assert!(todo_result.contains("\"name\":\"Ada\""), "{todo_result}");
    }

    #[tokio::test]
    async fn filters_and_paginates() {
        let result = run("{ users(filter: { name: { startsWith: \"A\" } }, first: 1) { nodes { name } totalCount hasNextPage } }").await;
        println!("{result}");
        assert!(result.contains("\"name\":\"Ada\""), "{result}");
        assert!(result.contains("\"totalCount\":\"1\""), "{result}");
        assert!(result.contains("\"hasNextPage\":false"), "{result}");

        let result = run("{ users(filter: { or: [{ active: { eq: false } }, { name: { eq: \"Nobody\" } }] }) { nodes { name } totalCount } }").await;
        println!("{result}");
        assert!(result.contains("\"name\":\"Bob\""), "{result}");
        assert!(result.contains("\"totalCount\":\"1\""), "{result}");
    }

    #[test]
    fn filters_render_parameterized_sql() {
        use wormx::{SqlWriter, SqliteDialect};
        use wormx_juniper::filters::{BoolFilter, StringFilter};

        let filter = UsersFilter {
            name: Some(StringFilter {
                contains: Some("ad".to_owned()),
                starts_with: Some("A".to_owned()),
                ..Default::default()
            }),
            active: Some(BoolFilter {
                eq: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut expr = filter.to_expr::<SqliteDialect>().expect("filter expr");
        let mut writer = SqlWriter::new(SqliteDialect);
        expr.render(&mut writer).expect("render filter");
        let (sql, _) = writer.finish();
        assert!(sql.contains("LIKE"), "{sql}");
        assert!(sql.contains("="), "{sql}");
        assert!(
            !sql.contains("ad"),
            "value must be bound, not interpolated: {sql}"
        );
    }

    #[test]
    fn read_path_does_not_require_supports_returning() {
        #[derive(Clone)]
        struct NoReturning;

        impl wormx::Dialect for NoReturning {
            type DB = sqlx::Sqlite;
            type Select = wormx::SqlSelect;
            type Insert = wormx::SqlInsert;
            type Update = wormx::SqlUpdate;
            type Delete = wormx::SqlDelete;
            type Upsert = wormx::SqlUpsert;

            fn quote_ident(&self, name: &str) -> String {
                format!("\"{}\"", name.replace('\"', "\"\""))
            }
        }

        impl wormx::SqlSyntax for NoReturning {}

        fn _assert_compiles(db: &wormx::Db<NoReturning>) {
            std::mem::drop(UsersRepository::<NoReturning>::connection(
                db, None, None, None, None,
            ));
        }

        let _ = NoReturning;
    }

    #[tokio::test]
    async fn upsert_uses_native_conflict_clause() {
        let results = run_many(&[
            "mutation { upsertUser(input: { id: \"9\", name: \"Dana\", email: \"dana@example.com\", active: true }) { id name email active } }",
            "mutation { upsertUser(input: { id: \"9\", name: \"Dana Two\", email: \"dana2@example.com\", active: false }) { id name email active } }",
        ])
        .await;
        println!("{results:?}");
        assert!(results[0].contains("\"name\":\"Dana\""), "{}", results[0]);
        assert!(
            results[1].contains("\"name\":\"Dana Two\""),
            "{}",
            results[1]
        );
        assert!(results[1].contains("\"active\":false"), "{}", results[1]);
    }

    #[tokio::test]
    async fn mutations_roundtrip() {
        let results = run_many(&[
            "mutation { createUser(input: { name: \"Carol\", active: true }) { id name email active } }",
            "mutation { updateUser(id: \"3\", input: { email: \"carol@example.com\", active: false }) { id name email active } }",
            "mutation { deleteUser(id: \"3\") { id name } }",
        ])
        .await;
        println!("{results:?}");
        assert!(results[0].contains("\"name\":\"Carol\""), "{}", results[0]);
        assert!(results[0].contains("\"active\":true"), "{}", results[0]);
        assert!(results[1].contains("carol@example.com"), "{}", results[1]);
        assert!(results[1].contains("\"active\":false"), "{}", results[1]);
        assert!(results[2].contains("\"name\":\"Carol\""), "{}", results[2]);
    }
}
