use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use sha2::{Digest, Sha256};

use crate::models::{ApiToken, User};

#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token() else {
            return Ok(None);
        };

        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Ok(None);
        }

        let hash = hex::encode(Sha256::digest(trimmed.as_bytes()));
        let Some(mut record) = ApiToken::query().filter(ApiToken::token_hash.eq(&hash)).first().await? else {
            return Ok(None);
        };

        let now = laravel::now().timestamp();
        if record.expires_at.is_some_and(|exp| exp <= now) {
            return Ok(None);
        }

        update!(record {
            last_used_at: Some(now),
        })
        .await?;

        User::find(record.user_id).await
    }
}
