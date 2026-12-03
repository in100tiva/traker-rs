use laravel::prelude::*;
use laravel::view::Html;

const FALLBACK_HTML: &str = r#"<!doctype html>
<html lang="pt-BR" class="dark">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Streaks — Tracker de Hábitos</title>
  </head>
  <body>
    <div id="root">Traker API ready. Build frontend assets with npm run build.</div>
  </body>
</html>
"#;

pub async fn show(request: Request) -> laravel::Result<Html> {
    if request.path().starts_with("/api") {
        laravel::abort!(404);
    }

    let path = laravel::config().app.base_path.join("resources/views/app.html");
    match tokio::fs::read_to_string(path).await {
        Ok(html) => Ok(Html::raw(html)),
        Err(_) => Ok(Html::raw(FALLBACK_HTML)),
    }
}
