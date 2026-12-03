use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

const DEFAULT_SQLITE_URL: &str =
    "sqlite://storage/app/traker.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000";

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    let url = env.get::<String>("DATABASE_URL").filter(|v| !v.is_empty());

    if env.get::<String>("DB_CONNECTION").is_none() && url.is_none() {
        database.default = "sqlite".into();
    }

    database
        .add_connection("sqlite", ConnectionConfig::new(DEFAULT_SQLITE_URL))
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/traker"),
        )
        .apply_env(env);

    let effective_url = url.as_deref().unwrap_or(DEFAULT_SQLITE_URL);
    if effective_url.starts_with("sqlite://") && !effective_url.contains(":memory:") {
        let _ = std::fs::create_dir_all("storage/app");
    }

    database
}
