use laravel::auth::Authenticate;
use laravel::prelude::*;

use crate::http::handlers::{auth, backup, completions, dashboard, gamification, habits, settings, spa, tokens};

pub fn routes(route: &mut Router) {
    route.get("/", spa::show);

    route.prefix("/api").group(|route| {
        route.get("/auth/me", auth::me);
        route.post("/auth/register", auth::register);
        route.post("/auth/login", auth::login);

        route.middleware(Authenticate).group(|route| {
            route.post("/auth/logout", auth::logout);
            route.patch("/auth/profile", auth::update_profile);

            route.get("/habits", habits::index);
            route.post("/habits", habits::store);
            route.post("/habits/reorder", habits::reorder);
            route.get("/habits/{habit}", habits::show);
            route.get("/habits/{habit}/insights", habits::insights);
            route.patch("/habits/{habit}", habits::update_habit);
            route.delete("/habits/{habit}", habits::destroy);
            route.post("/habits/{habit}/archive", habits::archive);
            route.post("/habits/{habit}/unarchive", habits::unarchive);
            route.post("/habits/{habit}/pause", habits::pause);
            route.post("/habits/{habit}/resume", habits::resume);

            route.post("/habits/{habit}/toggle", completions::toggle);
            route.post("/habits/{habit}/increment", completions::increment);
            route.put("/habits/{habit}/note", completions::set_note);

            route.get("/completions", completions::index);
            route.get("/freezes", completions::list_freezes);
            route.post("/freezes", completions::store_freeze);

            route.get("/dashboard", dashboard::show);
            route.post("/bootstrap/demo", dashboard::bootstrap_demo);

            route.get("/settings", settings::index);
            route.put("/settings", settings::update_settings);

            route.get("/events", gamification::events_index);
            route.post("/events", gamification::events_store);
            route.get("/gamification", gamification::index);

            route.get("/backup/export", backup::export);
            route.post("/backup/import", backup::import);

            route.get("/tokens", tokens::index);
            route.post("/tokens", tokens::store);
            route.delete("/tokens/{api_token}", tokens::destroy);
        });
    });

    route.fallback(spa::show);
}
