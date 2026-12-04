use laravel::prelude::*;

use crate::http::handlers::{health, public_svg};

pub fn routes(route: &mut Router) {
    route.get("/health", health::show);

    route.get("/u/{username}/heatmap.svg", public_svg::heatmap);
    route.get("/u/{username}/habits/{slug_svg}", public_svg::habit);
}
