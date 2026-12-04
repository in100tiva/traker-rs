use laravel::auth::Authenticate;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::ApiTokens;
use crate::http::handlers::api_v1;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .prefix("/v1")
        .middleware(Authenticate::via::<ApiTokens>())
        .group(|route| {
            route.get("/habits", api_v1::habits_index);
            route.post("/habits/{habit}/check-in", api_v1::check_in);
            route.get("/habits/{habit}/streak", api_v1::habit_streak);
        });

    route.fallback(async || laravel::abort(404));
}
