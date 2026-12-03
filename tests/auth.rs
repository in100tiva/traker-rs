use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

fn app_no_registration() -> Application {
    app::testing::configure()
        .with_env("ALLOW_REGISTRATION", "false")
        .create()
}

#[laravel::test]
async fn me_returns_null_when_guest_and_sets_xsrf_cookie(app: Application) {
    app.get("/api/auth/me")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "user": null,
            "allowRegistration": true,
        }))
        .assert_cookie_present("XSRF-TOKEN");
}

#[laravel::test]
async fn register_auto_generates_username_logs_in_and_persists_session(app: Application) {
    let first = app
        .post("/api/auth/register")
        .json(json!({
            "name": "Maria Silva",
            "email": "Maria.Silva@Example.com",
            "password": "secret-password-123",
            "passwordConfirmation": "secret-password-123"
        }))
        .await;
    first
        .assert_created()
        .assert_json_path("user.email", "maria.silva@example.com")
        .assert_json_path("user.username", "maria-silva")
        .assert_json_path("user.timezone", "America/Sao_Paulo");

    app.get("/api/auth/me")
        .with_cookies_from(&first)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("user.email", "maria.silva@example.com");

    // Segundo registro com mesmo prefixo de e-mail gera username único
    app.post("/api/auth/register")
        .json(json!({
            "name": "Maria Outro",
            "email": "maria.silva@other.com",
            "password": "secret-password-123",
            "passwordConfirmation": "secret-password-123"
        }))
        .await
        .assert_created()
        .assert_json_path("user.username", "maria-silva-2");

    // E-mail duplicado e confirmação divergente retornam 422
    app.post("/api/auth/register")
        .json(json!({
            "name": "Duplicado",
            "email": "maria.silva@example.com",
            "password": "secret-password-123",
            "passwordConfirmation": "secret-password-123"
        }))
        .await
        .assert_invalid(&["email"]);

    app.post("/api/auth/register")
        .json(json!({
            "name": "Mismatch",
            "email": "mismatch@example.com",
            "password": "secret-password-123",
            "passwordConfirmation": "outra-senha-123"
        }))
        .await
        .assert_invalid(&["password"]);
}

#[laravel::test(app = app_no_registration)]
async fn registration_disabled_returns_403_and_exposes_flag(app: Application) {
    app.get("/api/auth/me")
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({
            "user": null,
            "allowRegistration": false,
        }));

    app.post("/api/auth/register")
        .json(json!({
            "name": "Blocked User",
            "email": "blocked@example.com",
            "password": "secret-password-123"
        }))
        .await
        .assert_forbidden();
}

#[laravel::test]
async fn login_accepts_email_or_username_updates_profile_and_logs_out(app: Application) -> laravel::Result<()> {
    let _user = create!(User {
        name: "Ana Costa",
        email: "ana@example.com",
        username: Some("anacosta".to_owned()),
        timezone: "America/Sao_Paulo",
        is_public_profile: false,
        password: "super-secret-password",
    })
    .await?;

    // Senha errada -> 422
    app.post("/api/auth/login")
        .json(json!({
            "email": "anacosta",
            "password": "wrong-password"
        }))
        .await
        .assert_invalid(&["email"]);

    // Login por username
    let logged = app
        .post("/api/auth/login")
        .json(json!({
            "email": "AnaCosta",
            "password": "super-secret-password",
            "remember": true
        }))
        .await;
    logged.assert_ok().assert_json_path("user.email", "ana@example.com");

    // Atualização de perfil + validação de timezone
    app.patch("/api/auth/profile")
        .with_cookies_from(&logged)
        .json(json!({ "timezone": "Invalid/Timezone" }))
        .await
        .assert_invalid(&["timezone"]);

    app.patch("/api/auth/profile")
        .with_cookies_from(&logged)
        .json(json!({
            "name": "Ana C.",
            "timezone": "UTC",
            "isPublicProfile": true
        }))
        .await
        .assert_ok()
        .assert_json_path("user.name", "Ana C.")
        .assert_json_path("user.timezone", "UTC")
        .assert_json_path("user.isPublicProfile", true);

    // Logout limpa sessão
    let logged_out = app
        .post("/api/auth/logout")
        .with_cookies_from(&logged)
        .header("accept", "application/json")
        .await;
    logged_out.assert_ok().assert_json(json!({ "ok": true }));

    app.get("/api/auth/me")
        .with_cookies_from(&logged_out)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("user", json!(null));

    Ok(())
}

#[laravel::test]
async fn cross_site_mutation_without_xsrf_token_is_rejected(app: Application) {
    app.post("/api/auth/login")
        .header("sec-fetch-site", "cross-site")
        .json(json!({
            "email": "user@example.com",
            "password": "secret"
        }))
        .await
        .assert_status(419);
}
