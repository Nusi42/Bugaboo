//! The count of the rows of a table that name a record, for the tests of this crate that check
//! what a purge or a removal left behind.

use bb_testing::Failure;
use sea_query::{Expr, ExprTrait as _, IntoColumnRef, IntoTableRef, Query};

use crate::AuthStorage;
use crate::schema::Computed;

/// How many rows of `table` have `id` in `column`.
pub(crate) async fn rows_naming(
    storage: &AuthStorage,
    table: impl IntoTableRef,
    column: impl IntoColumnRef,
    id: Vec<u8>,
) -> Result<i64, Failure> {
    let mut count = Query::select();
    count
        .expr_as(Expr::cust("COUNT(*)"), Computed::Total)
        .from(table)
        .and_where(Expr::col(column).eq(id));
    Ok(storage
        .database()
        .fetch_optional(&count)
        .await?
        .ok_or("no count")?
        .get(Computed::Total)?)
}
