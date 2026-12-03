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

pub async fn show() -> Html {
    let path = laravel::config().app.base_path.join("resources/views/app.html");
    match tokio::fs::read_to_string(path).await {
        Ok(html) => Html::raw(html),
        Err(_) => Html::raw(FALLBACK_HTML),
    }
}
