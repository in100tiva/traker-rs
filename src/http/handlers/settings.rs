use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::http::handlers::dto::load_user_settings_map;
use crate::models::{Setting, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateSettingsInput {
    #[validate(max_length(128))]
    pub key: Option<String>,
    pub value: Option<Value>,
    pub settings: Option<HashMap<String, Value>>,
}

pub fn serialize_setting_value(value: Value) -> String {
    match value {
        Value::String(text) => text,
        Value::Null => String::new(),
        other => serde_json::to_string(&other).unwrap_or_default(),
    }
}

pub async fn upsert_setting(user_id: u64, key: &str, value: &str) -> laravel::Result<()> {
    let existing = Setting::query()
        .filter(Setting::user_id.eq(user_id))
        .filter(Setting::key.eq(key))
        .first()
        .await?;

    match existing {
        Some(mut row) => {
            update!(row { value }).await?;
        }
        None => {
            let _ = create!(Setting { user_id, key, value }).await?;
        }
    }

    Ok(())
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let settings = load_user_settings_map(user.id).await?;
    Ok(Json(json!({ "settings": settings })))
}

pub async fn update_settings(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<UpdateSettingsInput>,
) -> laravel::Result<Json<Value>> {
    let mut entries: Vec<(String, String)> = Vec::new();

    if let Some(key) = form.key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        let val = serialize_setting_value(form.value.unwrap_or(Value::Null));
        entries.push((key.to_owned(), val));
    }

    if let Some(batch) = form.settings {
        for (raw_key, val) in batch {
            let key = raw_key.trim();
            if key.is_empty() {
                invalid!(settings => "As chaves de configuração não podem ficar vazias.");
            }
            if key.len() > 128 {
                invalid!(settings => "Chave de configuração excede 128 caracteres.");
            }
            entries.push((key.to_owned(), serialize_setting_value(val)));
        }
    }

    if entries.is_empty() {
        invalid!(key => "Informe 'key' com 'value' ou o objeto 'settings'.");
    }

    db::transaction(async |_| {
        for (key, value) in &entries {
            upsert_setting(user.id, key, value).await?;
        }
        Ok(())
    })
    .await?;

    let settings = load_user_settings_map(user.id).await?;
    Ok(Json(json!({ "settings": settings })))
}
