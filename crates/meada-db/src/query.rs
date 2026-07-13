use anyhow::Context;
use surrealdb::IndexedResults;
use surrealdb::types::SurrealValue;

pub fn take_one<T: SurrealValue>(
    response: &mut IndexedResults,
    message: &'static str,
) -> anyhow::Result<T> {
    let row: Option<T> = response.take(0)?;
    row.context(message)
}

pub fn take_vec<T: SurrealValue>(response: &mut IndexedResults) -> anyhow::Result<Vec<T>> {
    let rows: Vec<T> = response.take(0)?;
    Ok(rows)
}

pub fn take_option<T: SurrealValue>(
    response: &mut IndexedResults,
) -> anyhow::Result<Option<T>> {
    Ok(response.take(0)?)
}
