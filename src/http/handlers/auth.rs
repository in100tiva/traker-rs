use laravel::auth::{Auth, Authenticated};
use laravel::config::Section;
use laravel::hash::Password;
use laravel::http::Created;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Sometimes, invalid};
use serde_json::{Value, json};

use crate::config::services::Registration;
use crate::domain::streak::slugify_habit_name;
use crate::http::handlers::dto::{UserDto, validate_timezone_str};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase")]
pub struct RegisterInput {
    #[validate(required, max_length(255))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    pub email: String,
    #[transform(lowercase)]
    #[validate(max_length(64), alpha_dash)]
    pub username: Option<String>,
    #[validate(required, min_length(8))]
    pub password: Password,
    #[serde(alias = "password_confirmation")]
    pub password_confirmation: Option<Password>,
    #[validate(max_length(100))]
    pub timezone: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
#[serde(rename_all = "camelCase")]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, max_length(255))]
    #[serde(alias = "username")]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileInput {
    #[validate(required, max_length(255))]
    pub name: Sometimes<String>,
    #[transform(lowercase)]
    #[validate(max_length(64), alpha_dash)]
    pub username: Sometimes<Option<String>>,
    #[validate(required, max_length(100))]
    pub timezone: Sometimes<String>,
    pub is_public_profile: Sometimes<bool>,
}

pub async fn me(auth: Auth<User>, registration: Section<Registration>) -> laravel::Result<Json<Value>> {
    let user = auth.user().await?.map(UserDto::from);
    Ok(Json(json!({
        "user": user,
        "allowRegistration": registration.allowed,
    })))
}

pub async fn register(
    auth: Auth<User>,
    registration: Section<Registration>,
    Valid(form): Valid<RegisterInput>,
) -> laravel::Result<Created<Value>> {
    if !registration.allowed {
        laravel::abort!(403, "O registro de novas contas está desabilitado neste servidor.");
    }

    if let Some(conf) = &form.password_confirmation
        && conf.as_str() != form.password.as_str()
    {
        invalid!(password => "A confirmação de senha não confere.");
    }

    let timezone = match form.timezone.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(tz) => {
            validate_timezone_str(tz)?;
            tz.to_owned()
        }
        None => "America/Sao_Paulo".to_owned(),
    };

    let username = match form.username.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(chosen) => {
            let taken = User::query().filter(User::username.eq(chosen)).exists().await?;
            if taken {
                invalid!(username => "Este nome de usuário já está em uso.");
            }
            chosen.to_owned()
        }
        None => unique_auto_username(&form.email, &form.name).await?,
    };

    let user = create!(User {
        name: form.name.trim(),
        email: &form.email,
        username: Some(username),
        timezone,
        is_public_profile: false,
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;

    Ok(Created(json!({ "user": UserDto::from(user) })))
}

pub async fn login(auth: Auth<User>, Valid(form): Valid<LoginInput>) -> laravel::Result<Json<Value>> {
    let candidate = User::query()
        .filter(User::email.eq(&form.email) | User::username.eq(&form.email))
        .first()
        .await?;

    let lookup_email = candidate
        .as_ref()
        .map(|u| u.email.as_str())
        .unwrap_or(form.email.as_str());

    let Some(user) = auth.validate(lookup_email, &form.password).await? else {
        invalid!(email => "Essas credenciais não correspondem aos nossos registros.");
    };

    auth.login(&user).remember(form.remember).await?;

    Ok(Json(json!({ "user": UserDto::from(user) })))
}

pub async fn logout(_user: Authenticated<User>, auth: Auth<User>) -> laravel::Result<Json<Value>> {
    auth.logout().await?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn update_profile(
    Authenticated(mut user): Authenticated<User>,
    Valid(form): Valid<UpdateProfileInput>,
) -> laravel::Result<Json<Value>> {
    let name = match form.name {
        Sometimes::Present(n) => n.trim().to_owned(),
        Sometimes::Missing => user.name.clone(),
    };

    let username = match form.username {
        Sometimes::Present(username_opt) => match username_opt.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) {
            Some(chosen) => {
                let taken = User::query()
                    .filter(User::username.eq(&chosen))
                    .filter(User::id.ne(user.id))
                    .exists()
                    .await?;
                if taken {
                    invalid!(username => "Este nome de usuário já está em uso.");
                }
                Some(chosen)
            }
            None => None,
        },
        Sometimes::Missing => user.username.clone(),
    };

    let timezone = match form.timezone {
        Sometimes::Present(tz) => {
            let trimmed = tz.trim();
            validate_timezone_str(trimmed)?;
            trimmed.to_owned()
        }
        Sometimes::Missing => user.timezone.clone(),
    };

    let is_public_profile = match form.is_public_profile {
        Sometimes::Present(v) => v,
        Sometimes::Missing => user.is_public_profile,
    };

    update!(user {
        name,
        username,
        timezone,
        is_public_profile,
    })
    .await?;

    Ok(Json(json!({ "user": UserDto::from(user) })))
}

async fn unique_auto_username(email: &str, name: &str) -> laravel::Result<String> {
    let seed = email
        .split('@')
        .next()
        .filter(|part| !part.trim().is_empty())
        .unwrap_or(name);
    let mut base = slugify_habit_name(seed);
    if base.len() > 48 {
        base.truncate(48);
        base = base.trim_end_matches('-').to_owned();
        if base.is_empty() {
            base = "usuario".to_owned();
        }
    }

    if !User::query().filter(User::username.eq(&base)).exists().await? {
        return Ok(base);
    }

    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !User::query().filter(User::username.eq(&candidate)).exists().await? {
            return Ok(candidate);
        }
        suffix += 1;
    }
}
