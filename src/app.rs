use std::net::IpAddr;

use laravel::foundation::ApplicationBuilder;
use laravel::{Application, model};

use crate::models::User;
use crate::routes;

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_middleware(|middleware, config| {
            middleware.trust_proxies(["*"]);
            middleware.trust_hosts(trusted_hosts(&config.app.url));
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .routes(routes::public::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
}

pub fn create() -> Application {
    configure().create()
}

fn trusted_hosts(app_url: &str) -> Vec<String> {
    if let Ok(raw) = std::env::var("TRUSTED_HOSTS") {
        let extra: Vec<String> = raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if extra.iter().any(|h| h == "*") {
            return vec!["*".to_owned()];
        }
        if !extra.is_empty() {
            let mut list = default_loopback_hosts();
            append_app_host(&mut list, app_url);
            list.extend(extra);
            return list;
        }
    }

    let mut list = default_loopback_hosts();
    append_app_host(&mut list, app_url);
    list
}

fn default_loopback_hosts() -> Vec<String> {
    vec!["127.0.0.1".to_owned(), "localhost".to_owned(), "[::1]".to_owned()]
}

fn append_app_host(list: &mut Vec<String>, app_url: &str) {
    let authority = app_url
        .split_once("://")
        .map_or(app_url, |(_, rest)| rest)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();

    let host = authority.strip_prefix('[').map_or_else(
        || authority.split(':').next().unwrap_or_default(),
        |rest| {
            rest.split_once(']')
                .map_or(authority, |(ip, _)| &authority[..ip.len() + 2])
        },
    );

    if host.is_empty() {
        return;
    }

    if !list.iter().any(|h| h.eq_ignore_ascii_case(host)) {
        list.push(host.to_owned());
    }

    let is_domain = host.contains('.')
        && !host.starts_with('[')
        && host.parse::<IpAddr>().is_err()
        && !host.eq_ignore_ascii_case("localhost");
    if is_domain {
        let wildcard = format!("*.{host}");
        if !list.iter().any(|h| h.eq_ignore_ascii_case(&wildcard)) {
            list.push(wildcard);
        }
    }
}
