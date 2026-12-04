use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

fn production_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_URL", "https://habits.example.com"),
            ("DATABASE_URL", "sqlite::memory:"),
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "memory"),
        ])
        .create()
}

#[laravel::test]
async fn the_health_endpoint_checks_database(app: Application) {
    app.get("/health")
        .await
        .assert_ok()
        .assert_json(json!({ "status": "ok", "database": "ok" }));
}

#[laravel::test(app = production_app)]
async fn production_trusts_loopback_healthchecks_and_app_url_hosts_only(app: Application) {
    for host in [
        "127.0.0.1:8000",
        "localhost:8000",
        "habits.example.com",
        "sub.habits.example.com",
    ] {
        app.get("/api/version")
            .header("host", host)
            .await
            .assert_ok()
            .assert_json(json!({ "laravel": laravel::VERSION }));
    }

    app.get("/api/version")
        .header("host", "evil.example.net")
        .await
        .assert_status(400);
}
