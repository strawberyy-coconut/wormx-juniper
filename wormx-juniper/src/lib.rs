//! Automatic GraphQL entity integration between `wormx-core` and `juniper`.
//!
//! The crate is deliberately dialect-agnostic: it never depends on a database
//! driver or enables driver features. Dialect-specific generated code is
//! generic over `wormx_core::Dialect`, and capability-specific helpers are
//! gated by `wormx_core::Supports*` marker traits at the type level.

pub use juniper;
pub use wormx_core;

pub use wormx_juniper_macros::{JuniperEntity, entity};

use wormx_core::{Db, Dialect};

/// Request context used by generated GraphQL entity resolvers.
///
/// Generic over the dialect so the same generated code works with any
/// `wormx_core::Dialect` implementation.
#[derive(Clone)]
pub struct Context<D>
where
    D: Dialect + Clone,
{
    db: Db<D>,
}

impl<D> Context<D>
where
    D: Dialect + Clone,
{
    /// Creates a context from a wormx database handle.
    pub fn new(db: Db<D>) -> Self {
        Self { db }
    }

    /// Returns the database handle.
    pub fn db(&self) -> &Db<D> {
        &self.db
    }
}

impl<D> juniper::Context for Context<D> where D: Dialect + Clone + Send + Sync + 'static {}

/// Extension point for using a custom Juniper context with generated entities.
///
/// Implement this trait for your context type and pass `context = YourContext`
/// to the entity macro.
pub trait WormxContext: Send + Sync + 'static {
    /// The wormx dialect used by this context.
    type Dialect: Dialect + Clone + Send + Sync + 'static;

    /// Returns the database handle.
    fn db(&self) -> &Db<Self::Dialect>;
}

impl<D> WormxContext for Context<D>
where
    D: Dialect + Clone + Send + Sync + 'static,
{
    type Dialect = D;

    fn db(&self) -> &Db<D> {
        &self.db
    }
}

/// Marker error helper used by generated code when a nullable scalar is
/// required.
pub type FieldError = juniper::FieldError;

/// A 64-bit signed integer GraphQL scalar.
///
/// GraphQL's built-in `Int` is 32-bit, so `i64` columns are exposed through
/// this scalar. It serializes as a string to preserve the full range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, juniper::GraphQLScalar)]
#[graphql(
    name = "BigInt",
    to_output_with = bigint_to_output,
    from_input_with = bigint_from_input,
    parse_token_with = bigint_parse_token
)]
pub struct BigInt(pub i64);

impl From<i64> for BigInt {
    fn from(value: i64) -> Self {
        Self(value)
    }
}

impl From<BigInt> for i64 {
    fn from(value: BigInt) -> Self {
        value.0
    }
}

fn bigint_to_output<S: juniper::ScalarValue>(value: &BigInt) -> S {
    S::from_displayable(&value.0)
}

fn bigint_from_input(
    value: &juniper::Scalar<impl juniper::ScalarValue>,
) -> Result<BigInt, Box<str>> {
    if let Some(int) = value.try_to_int() {
        return Ok(BigInt(i64::from(int)));
    }
    if let Some(string) = value.try_to_string() {
        return string
            .parse::<i64>()
            .map(BigInt)
            .map_err(|_| format!("invalid BigInt: {string}").into());
    }
    Err(format!("expected BigInt, found: {value}").into())
}

fn bigint_parse_token<S: juniper::ScalarValue>(
    value: juniper::ScalarToken<'_>,
) -> juniper::ParseScalarResult<S> {
    <i32 as juniper::ParseScalarValue<S>>::from_str(value)
        .or_else(|_| <String as juniper::ParseScalarValue<S>>::from_str(value))
}

/// Direction for order terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, juniper::GraphQLEnum)]
#[graphql(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderDirection {
    Asc,
    Desc,
}

/// Shared filter input types.
pub mod filters {
    use super::{BigInt, juniper};

    /// Filter operations for string-valued columns.
    #[derive(Debug, Clone, Default, juniper::GraphQLInputObject)]
    pub struct StringFilter {
        pub eq: Option<String>,
        pub ne: Option<String>,
        pub r#in: Option<Vec<String>>,
        pub not_in: Option<Vec<String>>,
        pub contains: Option<String>,
        pub starts_with: Option<String>,
        pub ends_with: Option<String>,
        pub like: Option<String>,
        pub is_null: Option<bool>,
    }

    /// Filter operations for 32-bit integer columns.
    #[derive(Debug, Clone, Default, juniper::GraphQLInputObject)]
    pub struct IntFilter {
        pub eq: Option<i32>,
        pub ne: Option<i32>,
        pub gt: Option<i32>,
        pub gte: Option<i32>,
        pub lt: Option<i32>,
        pub lte: Option<i32>,
        pub r#in: Option<Vec<i32>>,
        pub not_in: Option<Vec<i32>>,
        pub is_null: Option<bool>,
    }

    /// Filter operations for 64-bit integer columns.
    #[derive(Debug, Clone, Default, juniper::GraphQLInputObject)]
    pub struct BigIntFilter {
        pub eq: Option<BigInt>,
        pub ne: Option<BigInt>,
        pub gt: Option<BigInt>,
        pub gte: Option<BigInt>,
        pub lt: Option<BigInt>,
        pub lte: Option<BigInt>,
        pub r#in: Option<Vec<BigInt>>,
        pub not_in: Option<Vec<BigInt>>,
        pub is_null: Option<bool>,
    }

    /// Filter operations for floating-point columns.
    #[derive(Debug, Clone, Default, juniper::GraphQLInputObject)]
    pub struct FloatFilter {
        pub eq: Option<f64>,
        pub ne: Option<f64>,
        pub gt: Option<f64>,
        pub gte: Option<f64>,
        pub lt: Option<f64>,
        pub lte: Option<f64>,
        pub r#in: Option<Vec<f64>>,
        pub not_in: Option<Vec<f64>>,
        pub is_null: Option<bool>,
    }

    /// Filter operations for boolean columns.
    #[derive(Debug, Clone, Default, juniper::GraphQLInputObject)]
    pub struct BoolFilter {
        pub eq: Option<bool>,
        pub ne: Option<bool>,
        pub is_null: Option<bool>,
    }

    /// Escapes SQL `LIKE` wildcards in a literal string.
    pub fn escape_like(value: &str) -> String {
        value
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    }
}

/// Runtime helpers used by generated code.
#[doc(hidden)]
pub mod __private {
    pub use crate::juniper;
    pub use crate::wormx_core;
    pub use crate::{BigInt, Context, OrderDirection, WormxContext};
    pub use sqlx_core;
}
