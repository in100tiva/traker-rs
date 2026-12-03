use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_access_habits_and_unknown_api_route_returns_404(app: Application) {
    app.get("/api/habits")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();

    app.get("/api/rota-que-nao-existe")
        .header("accept", "application/json")
        .await
        .assert_not_found();
}

#[laravel::test]
async fn habits_crud_reorder_states_and_cross_user_isolation(app: Application) -> laravel::Result<()> {
    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;

    // Criação com deduplicação de slug e triggerValue objeto JSON
    let first = app
        .post("/api/habits")
        .acting_as(&alice)
        .json(json!({
            "name": "Meditação Matinal",
            "emoji": "🧘",
            "color": "#c8523b",
            "targetPerWeek": 5,
            "targetPerDay": 2,
            "unit": "sessões",
            "schedule": 62,
            "triggerType": "after_habit",
            "triggerValue": { "cue": "Depois do café" }
        }))
        .await;
    first
        .assert_created()
        .assert_json_path("habit.slug", "meditacao-matinal")
        .assert_json_path("habit.schedule", 62);

    let second = app
        .post("/api/habits")
        .acting_as(&alice)
        .json(json!({
            "name": "Meditação Matinal",
            "color": "#22c55e"
        }))
        .await;
    second
        .assert_created()
        .assert_json_path("habit.slug", "meditacao-matinal-2");

    let first_id: u64 = first.json()["habit"]["id"].as_u64().unwrap();
    let second_id: u64 = second.json()["habit"]["id"].as_u64().unwrap();

    // Cross-user isolation via HabitPolicy (404)
    app.get(format!("/api/habits/{first_id}"))
        .acting_as(&bob)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    app.patch(format!("/api/habits/{first_id}"))
        .acting_as(&bob)
        .json(json!({ "name": "Hacked" }))
        .await
        .assert_not_found();

    app.delete(format!("/api/habits/{first_id}"))
        .acting_as(&bob)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    // Reorder inverte a ordem
    app.post("/api/habits/reorder")
        .acting_as(&alice)
        .json(json!({ "orderedIds": [second_id, first_id] }))
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    app.get("/api/habits")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("habits.0.id", second_id)
        .assert_json_path("habits.1.id", first_id);

    // Pause / Resume / Archive / Unarchive
    app.post(format!("/api/habits/{first_id}/pause"))
        .acting_as(&alice)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path_where("habit.pausedAt", |v: Option<String>| v.is_some());

    app.post(format!("/api/habits/{first_id}/resume"))
        .acting_as(&alice)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("habit.pausedAt", json!(null));

    app.post(format!("/api/habits/{first_id}/archive"))
        .acting_as(&alice)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path_where("habit.archivedAt", |v: Option<String>| v.is_some());

    // archived=false oculta arquivado; archived=all inclui
    app.get("/api/habits?archived=false")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("habits", 1);

    app.get("/api/habits?archived=all")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_count_at("habits", 2);

    app.post(format!("/api/habits/{first_id}/unarchive"))
        .acting_as(&alice)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("habit.archivedAt", json!(null));

    // Patch preserva campos omitidos e limpa campo explicitamente null
    app.patch(format!("/api/habits/{first_id}"))
        .acting_as(&alice)
        .json(json!({
            "description": "Nova descrição",
            "unit": null
        }))
        .await
        .assert_ok()
        .assert_json_path("habit.description", "Nova descrição")
        .assert_json_path("habit.unit", json!(null))
        .assert_json_path("habit.targetPerDay", 2);

    // Show & Insights
    app.get(format!("/api/habits/{first_id}"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("habit.id", first_id)
        .assert_json_path("insights.habit.id", first_id);

    // Delete remove o hábito
    app.delete(format!("/api/habits/{first_id}"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    app.get(format!("/api/habits/{first_id}"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    Ok(())
}
