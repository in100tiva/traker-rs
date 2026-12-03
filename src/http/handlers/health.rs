use laravel::db;
use laravel::prelude::*;
use serde_json::{Value, json};

pub async fn show() -> laravel::Result<Json<Value>> {
    let ping = db::query!("SELECT 1").scalar::<i64>().await?.unwrap_or(0);
    laravel::abort_if(ping != 1, 503)?;

    Ok(Json(json!({
        "status": "ok",
        "database": "ok",
    })))
}
