use std::sync::Arc;

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::Html,
    routing::{get, post},
};
use juniper::{
    DefaultScalarValue, EmptySubscription, FieldError, RootNode, graphql_object,
    http::{GraphQLRequest, GraphQLResponse, graphiql::graphiql_source},
};
use wormx::{Db, MssqlDialect};
use wormx_juniper::{BigInt, Context};

wormx_juniper::entity! { "app_users" }
wormx_juniper::entity! { "app_todos" }

struct Query;

fn field_error(error: impl std::fmt::Display) -> FieldError {
    FieldError::from(error.to_string())
}

#[graphql_object(context = Context<MssqlDialect>)]
impl Query {
    async fn users(
        ctx: &Context<MssqlDialect>,
        filter: Option<AppUsersFilter>,
        order: Option<Vec<AppUsersOrder>>,
        first: Option<i32>,
        offset: Option<i32>,
    ) -> Result<AppUsersConnection<MssqlDialect>, FieldError> {
        AppUsersRepository::<MssqlDialect>::connection(ctx.db(), filter, order, first, offset)
            .await
            .map_err(field_error)
    }

    async fn user(
        ctx: &Context<MssqlDialect>,
        id: BigInt,
    ) -> Result<Option<AppUsersGraphql<MssqlDialect>>, FieldError> {
        Ok(AppUsersRepository::<MssqlDialect>::find(ctx.db(), id.0)
            .await
            .map_err(field_error)?
            .map(AppUsersGraphql::new))
    }
}

struct Mutation;

#[graphql_object(context = Context<MssqlDialect>)]
impl Mutation {
    async fn create_user(
        ctx: &Context<MssqlDialect>,
        input: CreateAppUsersInput,
    ) -> Result<AppUsersGraphql<MssqlDialect>, FieldError> {
        Ok(AppUsersGraphql::new(
            AppUsersRepository::<MssqlDialect>::create(ctx.db(), input)
                .await
                .map_err(field_error)?,
        ))
    }

    async fn update_user(
        ctx: &Context<MssqlDialect>,
        id: BigInt,
        input: UpdateAppUsersInput,
    ) -> Result<Option<AppUsersGraphql<MssqlDialect>>, FieldError> {
        Ok(
            AppUsersRepository::<MssqlDialect>::update(ctx.db(), id.0, input)
                .await
                .map_err(field_error)?
                .into_iter()
                .next()
                .map(AppUsersGraphql::new),
        )
    }

    async fn delete_user(
        ctx: &Context<MssqlDialect>,
        id: BigInt,
    ) -> Result<Vec<AppUsersGraphql<MssqlDialect>>, FieldError> {
        Ok(AppUsersRepository::<MssqlDialect>::delete(ctx.db(), id.0)
            .await
            .map_err(field_error)?
            .into_iter()
            .map(AppUsersGraphql::new)
            .collect())
    }

    async fn update_user_limited(
        ctx: &Context<MssqlDialect>,
        id: BigInt,
        input: UpdateAppUsersInput,
        limit: i32,
    ) -> Result<Vec<AppUsersGraphql<MssqlDialect>>, FieldError> {
        Ok(AppUsersRepository::<MssqlDialect>::update_limited(
            ctx.db(),
            id.0,
            input,
            limit.max(0) as u64,
        )
        .await
        .map_err(field_error)?
        .into_iter()
        .map(AppUsersGraphql::new)
        .collect())
    }

    async fn delete_user_limited(
        ctx: &Context<MssqlDialect>,
        id: BigInt,
        limit: i32,
    ) -> Result<Vec<AppUsersGraphql<MssqlDialect>>, FieldError> {
        Ok(
            AppUsersRepository::<MssqlDialect>::delete_limited(ctx.db(), id.0, limit.max(0) as u64)
                .await
                .map_err(field_error)?
                .into_iter()
                .map(AppUsersGraphql::new)
                .collect(),
        )
    }
}

type Schema = RootNode<Query, Mutation, EmptySubscription<Context<MssqlDialect>>>;

#[derive(Clone)]
struct AppState {
    schema: Arc<Schema>,
    ctx: Context<MssqlDialect>,
}

async fn graphql_handler(
    State(state): State<AppState>,
    Json(request): Json<GraphQLRequest<DefaultScalarValue>>,
) -> (StatusCode, Json<GraphQLResponse<DefaultScalarValue>>) {
    let response = request.execute(&state.schema, &state.ctx).await;
    let status = if response.is_ok() {
        StatusCode::OK
    } else {
        StatusCode::BAD_REQUEST
    };
    (status, Json(response))
}

async fn graphiql_handler() -> Html<String> {
    Html(graphiql_source("/graphql", None))
}

async fn health_handler() -> &'static str {
    "ok"
}

async fn seed(ctx: &Context<MssqlDialect>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if AppUsersRepository::<MssqlDialect>::count(ctx.db(), None).await? != 0 {
        return Ok(());
    }

    let ada = AppUsersRepository::<MssqlDialect>::create(
        ctx.db(),
        CreateAppUsersInput {
            id: None,
            name: "Ada".to_owned(),
            email: Some("ada@example.com".to_owned()),
            active: Some(true),
        },
    )
    .await?;
    let _bob = AppUsersRepository::<MssqlDialect>::create(
        ctx.db(),
        CreateAppUsersInput {
            id: None,
            name: "Bob".to_owned(),
            email: None,
            active: Some(false),
        },
    )
    .await?;

    AppTodosRepository::<MssqlDialect>::create(
        ctx.db(),
        CreateAppTodosInput {
            id: None,
            user_id: BigInt(ada.id),
            title: "Design the schema".to_owned(),
            completed: Some(true),
        },
    )
    .await?;
    AppTodosRepository::<MssqlDialect>::create(
        ctx.db(),
        CreateAppTodosInput {
            id: None,
            user_id: BigInt(ada.id),
            title: "Query it with wormx-juniper".to_owned(),
            completed: Some(false),
        },
    )
    .await?;
    Ok(())
}

pub async fn router(
    db: Db<MssqlDialect>,
) -> Result<Router, Box<dyn std::error::Error + Send + Sync>> {
    let ctx = Context::new(db);
    seed(&ctx).await?;

    let state = AppState {
        schema: Arc::new(Schema::new(Query, Mutation, EmptySubscription::new())),
        ctx,
    };

    Ok(Router::new()
        .route("/", get(graphiql_handler))
        .route("/graphql", post(graphql_handler))
        .route("/health", get(health_handler))
        .with_state(state))
}
