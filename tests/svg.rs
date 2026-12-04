use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn public_svg_respects_privacy_escapes_xss_and_handles_etag_304(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let user = create!(User {
        name: "Ana <Dev>",
        email: "ana-svg@example.com",
        username: Some("anasvg".to_owned()),
        timezone: "UTC",
        is_public_profile: false,
        password: "secret-password-123",
    })
    .await?;

    let public_res = app
        .post("/api/habits")
        .acting_as(&user)
        .json(json!({
            "name": "Leitura <script>alert(1)</script> & Foco",
            "emoji": "📚",
            "color": "#c8523b",
            "isPublic": true
        }))
        .await;
    public_res.assert_created();
    let public_id = public_res.json()["habit"]["id"].as_u64().unwrap();
    let public_slug = public_res.json()["habit"]["slug"].as_str().unwrap().to_owned();

    let private_res = app
        .post("/api/habits")
        .acting_as(&user)
        .json(json!({
            "name": "Hábito Secreto",
            "isPublic": false
        }))
        .await;
    private_res.assert_created();
    let private_slug = private_res.json()["habit"]["slug"].as_str().unwrap().to_owned();

    app.post(format!("/api/habits/{public_id}/toggle"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10" }))
        .await
        .assert_ok();

    // Perfil privado bloqueia tudo com 404
    app.get("/u/anasvg/heatmap.svg").await.assert_not_found();
    app.get(format!("/u/anasvg/habits/{public_slug}.svg"))
        .await
        .assert_not_found();

    // Torna perfil público
    app.patch("/api/auth/profile")
        .acting_as(&user)
        .json(json!({ "isPublicProfile": true }))
        .await
        .assert_ok();

    // Hábito privado continua 404 mesmo em perfil público
    app.get(format!("/u/anasvg/habits/{private_slug}.svg"))
        .await
        .assert_not_found();

    // Heatmap público retorna SVG válido com headers de cache e ETag
    let heatmap_dark = app.get("/u/anasvg/heatmap.svg?theme=dark").await;
    heatmap_dark.assert_ok();
    assert_eq!(
        heatmap_dark.header("content-type"),
        Some("image/svg+xml; charset=utf-8")
    );
    assert_eq!(heatmap_dark.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(
        heatmap_dark.header("cache-control"),
        Some("public, max-age=300, stale-while-revalidate=600")
    );
    let heatmap_etag = heatmap_dark.header("etag").expect("etag presente").to_owned();
    assert!(heatmap_etag.starts_with('"') && heatmap_etag.ends_with('"'));
    assert!(heatmap_dark.text().contains("<svg"));

    // Theme light altera corpo e ETag
    let heatmap_light = app.get("/u/anasvg/heatmap.svg?theme=light").await;
    heatmap_light.assert_ok();
    assert_ne!(heatmap_light.header("etag"), Some(heatmap_etag.as_str()));

    // Habit SVG escapa <script> e suporta 304 Not Modified via If-None-Match
    let habit_svg = app.get(format!("/u/anasvg/habits/{public_slug}.svg?theme=dark")).await;
    habit_svg.assert_ok();
    let body = habit_svg.text();
    assert!(!body.contains("<script>"));
    assert!(body.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; Foco"));

    let habit_etag = habit_svg.header("etag").expect("etag do hábito").to_owned();
    let not_modified = app
        .get(format!("/u/anasvg/habits/{public_slug}.svg?theme=dark"))
        .header("if-none-match", &habit_etag)
        .await;
    not_modified.assert_status(304);
    assert_eq!(not_modified.header("etag"), Some(habit_etag.as_str()));

    // Também aceita ETag weak (W/...) no If-None-Match
    app.get(format!("/u/anasvg/habits/{public_slug}.svg?theme=dark"))
        .header("if-none-match", format!("W/{habit_etag}"))
        .await
        .assert_status(304);

    // Arquivar hábito oculta SVG público
    app.post(format!("/api/habits/{public_id}/archive"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_ok();

    app.get(format!("/u/anasvg/habits/{public_slug}.svg"))
        .await
        .assert_not_found();

    Ok(())
}
