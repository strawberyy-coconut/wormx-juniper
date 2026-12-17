mod app;

use sqlx_core::migrate::MigrateDatabase;
use sqlx_mssql_rs::{Mssql, MssqlPool};
use wormx::{Db, MssqlDialect};

const DEFAULT_URL: &str =
    "mssql://sa:Password1!@mssql:1433/wormx_juniper_example?encrypt=on&trust_certificate=true";
const DEFAULT_ADDR: &str = "0.0.0.0:8080";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let url = std::env::var("MSSQL_URL").unwrap_or_else(|_| DEFAULT_URL.to_owned());
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| DEFAULT_ADDR.to_owned());

    if !Mssql::database_exists(&url).await? {
        Mssql::create_database(&url).await?;
    }

    let pool = MssqlPool::connect(&url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let app = app::router(Db::new(pool, MssqlDialect)).await?;
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("GraphiQL: http://{addr}/");
    println!("GraphQL:  http://{addr}/graphql");

    axum::serve(listener, app).await?;
    Ok(())
}
