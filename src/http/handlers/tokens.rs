use laravel::auth::Authenticated;
use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::models::{ApiToken, User};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiTokenDto {
    pub id: u64,
    pub name: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

impl From<&ApiToken> for ApiTokenDto {
    fn from(token: &ApiToken) -> Self {
        Self {
            id: token.id,
            name: token.name.clone(),
            last_used_at: token.last_used_at,
            expires_at: token.expires_at,
            created_at: token.created_at,
        }
    }
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct StoreTokenInput {
    #[validate(required, max_length(100))]
    pub name: String,
    pub expires_at: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let tokens = ApiToken::query()
        .filter(ApiToken::user_id.eq(user.id))
        .order_by(ApiToken::id.desc())
        .get()
        .await?;

    let dtos: Vec<ApiTokenDto> = tokens.iter().map(ApiTokenDto::from).collect();
    Ok(Json(json!({ "tokens": dtos })))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreTokenInput>,
) -> laravel::Result<Created<Value>> {
    let expires_at = parse_optional_expiration(form.expires_at.as_deref())?;
    let plain_text = format!("trk_{}", laravel::str::random(40));
    let hash = hex::encode(Sha256::digest(plain_text.as_bytes()));

    let record = create!(ApiToken {
        user_id: user.id,
        name: form.name.trim(),
        token_hash: hash,
        last_used_at: None::<Timestamp>,
        expires_at,
    })
    .await?;

    Ok(Created(json!({
        "token": ApiTokenDto::from(&record),
        "plainTextToken": plain_text,
    })))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, token: ApiToken) -> laravel::Result<Json<Value>> {
    if token.user_id != user.id {
        laravel::abort!(404, "Token não encontrado.");
    }

    token.delete().await?;
    Ok(Json(json!({ "ok": true })))
}

fn parse_optional_expiration(raw: Option<&str>) -> laravel::Result<Option<Timestamp>> {
    let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };

    let ts = if let Ok(ts) = text.parse::<Timestamp>() {
        ts
    } else if let Ok(date) = text.parse::<Date>() {
        match date.at(23, 59, 59, 0).in_tz("UTC") {
            Ok(zoned) => zoned.timestamp(),
            Err(_) => invalid!(expiresAt => "Data de expiração inválida."),
        }
    } else {
        invalid!(expiresAt => "Formato de expiração inválido; use ISO-8601 ou YYYY-MM-DD.");
    };

    if ts <= laravel::now().timestamp() {
        invalid!(expiresAt => "A data de expiração deve estar no futuro.");
    }

    Ok(Some(ts))
}
