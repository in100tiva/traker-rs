use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn toggle_increment_note_and_milestones_award_xp_without_double_farming(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let user = create!(User {
        name: "Lucas",
        email: "lucas@example.com",
        timezone: "UTC",
        password: "secret-password-123",
    })
    .await?;

    let created = app
        .post("/api/habits")
        .acting_as(&user)
        .json(json!({ "name": "Escrever diário" }))
        .await;
    created.assert_created();
    let habit_id = created.json()["habit"]["id"].as_u64().unwrap();

    // 3 dias consecutivos -> atinge marco de 3 dias no 3º check-in
    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-08" }))
        .await
        .assert_ok()
        .assert_json_path("completed", true)
        .assert_json_path("xpDelta", 10);

    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-09" }))
        .await
        .assert_ok()
        .assert_json_path("completed", true)
        .assert_json_path("xpDelta", 12);

    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10" }))
        .await
        .assert_ok()
        .assert_json_path("completed", true)
        .assert_json_path("currentStreak", 3)
        .assert_json_path("newlyReachedMilestone", 3)
        .assert_json_path("xpDelta", 14 + 25);

    // Desmarcar e remarcar hoje não duplica XP
    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10" }))
        .await
        .assert_ok()
        .assert_json_path("completed", false)
        .assert_json_path("xpDelta", 0);

    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10" }))
        .await
        .assert_ok()
        .assert_json_path("completed", true)
        .assert_json_path("xpDelta", 0);

    // Incremento + nota + listagem por intervalo
    let water = app
        .post("/api/habits")
        .acting_as(&user)
        .json(json!({
            "name": "Água",
            "targetPerDay": 8,
            "unit": "copos"
        }))
        .await;
    water.assert_created();
    let water_id = water.json()["habit"]["id"].as_u64().unwrap();

    app.post(format!("/api/habits/{water_id}/increment"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10", "delta": 2 }))
        .await
        .assert_ok()
        .assert_json_path("completed", true)
        .assert_json_path("count", 2);

    app.post(format!("/api/habits/{water_id}/increment"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10", "delta": -1 }))
        .await
        .assert_ok()
        .assert_json_path("count", 1);

    app.put(format!("/api/habits/{water_id}/note"))
        .acting_as(&user)
        .json(json!({ "date": "2026-11-10", "note": "Meta em progresso" }))
        .await
        .assert_ok()
        .assert_json_path("completion.note", "Meta em progresso");

    app.get("/api/completions?from=2026-11-09&to=2026-11-10")
        .acting_as(&user)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("completions", 3);

    app.get(format!(
        "/api/completions?from=2026-11-09&to=2026-11-10&habitId={water_id}"
    ))
    .acting_as(&user)
    .header("accept", "application/json")
    .await
    .assert_ok()
    .assert_json_count_at("completions", 1)
    .assert_json_path("completions.0.habitId", water_id);

    Ok(())
}

#[laravel::test]
async fn freezes_enforce_monthly_quota_preserve_streak_and_dashboard_aggregates(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let alice = create!(User {
        name: "Alice",
        email: "alice-freeze@example.com",
        timezone: "UTC",
        password: "secret-password-123",
    })
    .await?;
    let bob = User::factory().create().await?;

    let created = app
        .post("/api/habits")
        .acting_as(&alice)
        .json(json!({ "name": "Correr" }))
        .await;
    created.assert_created();
    let habit_id = created.json()["habit"]["id"].as_u64().unwrap();

    // Marca dia 08 e dia 10, deixando dia 09 como lacuna
    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&alice)
        .json(json!({ "date": "2026-11-08" }))
        .await
        .assert_ok();
    app.post(format!("/api/habits/{habit_id}/toggle"))
        .acting_as(&alice)
        .json(json!({ "date": "2026-11-10" }))
        .await
        .assert_ok()
        .assert_json_path("currentStreak", 1);

    // Bob não pode congelar hábito de Alice
    app.post("/api/freezes")
        .acting_as(&bob)
        .json(json!({ "habitId": habit_id, "date": "2026-11-09" }))
        .await
        .assert_not_found();

    // Alice usa seu 1 freeze gratuito no mês 2026-11
    app.post("/api/freezes")
        .acting_as(&alice)
        .json(json!({
            "habitId": habit_id,
            "date": "2026-11-09",
            "reason": "streak_break"
        }))
        .await
        .assert_created()
        .assert_json_path("freeze.monthKey", "2026-11")
        .assert_json_path("remainingQuota", 0);

    // 2º freeze no mesmo mês no plano free retorna 422
    app.post("/api/freezes")
        .acting_as(&alice)
        .json(json!({
            "habitId": habit_id,
            "date": "2026-11-07"
        }))
        .await
        .assert_invalid(&["date"]);

    // Data inválida em dashboard retorna 422
    app.get("/api/dashboard?date=invalida")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_invalid(&["date"]);

    // Settings (individual e em lote) + Gamification + Events + Dashboard + Bootstrap Demo
    app.put("/api/settings")
        .acting_as(&alice)
        .json(json!({ "key": "soundEnabled", "value": true }))
        .await
        .assert_ok()
        .assert_json_path("settings.soundEnabled", "true");

    app.put("/api/settings")
        .acting_as(&alice)
        .json(json!({ "settings": { "plan_tier": "premium", "compact": false } }))
        .await
        .assert_ok()
        .assert_json_path("settings.plan_tier", "premium");

    app.post("/api/events")
        .acting_as(&alice)
        .json(json!({
            "type": "drop_grant",
            "payload": { "dropId": "spark", "bonusXp": 15 }
        }))
        .await
        .assert_created();

    app.get("/api/dashboard?date=2026-11-10")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        // Dia 08 + Freeze 09 + Dia 10 => currentStreak == 3!
        .assert_json_path("habits.0.currentStreak", 3)
        .assert_json_path("xpTotal", 10 + 10 + 15)
        .assert_json_path("freezesUsedThisMonth", 1)
        .assert_json_path("freezeQuota", 3)
        .assert_json_path("pendingToday.pending", 0)
        .assert_json_path("settings.soundEnabled", "true");

    app.get("/api/gamification")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("xpTotal", 35);

    // Bootstrap demo não duplica quando já há hábitos; para Bob (sem hábitos) cria apenas 1 vez
    app.post("/api/bootstrap/demo")
        .acting_as(&alice)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("created", 0);

    app.post("/api/bootstrap/demo")
        .acting_as(&bob)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path_where("created", |c: u64| c >= 1);

    app.post("/api/bootstrap/demo")
        .acting_as(&bob)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("created", 0);

    Ok(())
}
