use app::models::User;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn backup_export_v2_and_import_v1_v2_remap_ids_safely(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;

    // Alice cria hábito, completion, setting e freeze e exporta v2
    let h = app
        .post("/api/habits")
        .acting_as(&alice)
        .json(json!({ "name": "Treino", "color": "#c8523b" }))
        .await;
    h.assert_created();
    let alice_habit_id = h.json()["habit"]["id"].as_u64().unwrap();

    app.post(format!("/api/habits/{alice_habit_id}/toggle"))
        .acting_as(&alice)
        .json(json!({ "date": "2026-11-10" }))
        .await
        .assert_ok();

    app.put("/api/settings")
        .acting_as(&alice)
        .json(json!({ "key": "theme", "value": "terracotta" }))
        .await
        .assert_ok();

    app.post("/api/freezes")
        .acting_as(&alice)
        .json(json!({ "habitId": alice_habit_id, "date": "2026-11-09" }))
        .await
        .assert_created();

    let exported = app
        .get("/api/backup/export")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    exported
        .assert_ok()
        .assert_json_path("version", 2)
        .assert_json_count_at("habits", 1)
        .assert_json_count_at("completions", 1)
        .assert_json_count_at("freezes", 1);

    let exported_payload = exported.json();

    // Versão inválida falha com 422
    app.post("/api/backup/import")
        .acting_as(&bob)
        .json(json!({ "data": { "version": 99, "habits": [], "completions": [] }, "mode": "replace" }))
        .await
        .assert_invalid(&["data"]);

    // Bob importa um backup legado v1 com IDs string UUID e sem schedule/xpLog/freezes
    let v1_payload = json!({
        "version": 1,
        "exportedAt": "2026-11-01T10:00:00Z",
        "habits": [
            {
                "id": "legacy-uuid-1",
                "name": "Diário Legado",
                "color": "#22c55e",
                "targetPerWeek": 7
            }
        ],
        "completions": [
            {
                "habitId": "legacy-uuid-1",
                "date": "2026-11-09",
                "count": 1,
                "note": "Migrado v1"
            }
        ],
        "settings": [
            { "key": "onboardingDone", "value": true }
        ]
    });

    app.post("/api/backup/import")
        .acting_as(&bob)
        .json(json!({ "data": v1_payload, "mode": "replace" }))
        .await
        .assert_ok()
        .assert_json(json!({
            "imported": {
                "habits": 1,
                "completions": 1,
                "settings": 1,
                "xpLog": 0,
                "events": 0,
                "freezes": 0
            }
        }));

    let bob_dash = app
        .get("/api/dashboard?date=2026-11-10")
        .acting_as(&bob)
        .header("accept", "application/json")
        .await;
    bob_dash
        .assert_ok()
        .assert_json_path("habits.0.name", "Diário Legado")
        .assert_json_path("completions.0.note", "Migrado v1")
        .assert_json_path("settings.onboardingDone", "true");

    let bob_new_habit_id = bob_dash.json()["habits"][0]["id"].as_u64().unwrap();
    assert_eq!(
        bob_dash.json()["completions"][0]["habitId"].as_u64(),
        Some(bob_new_habit_id)
    );

    // Bob importa o export v2 da Alice em modo replace (não afeta Alice e remapeia IDs sob Bob)
    app.post("/api/backup/import")
        .acting_as(&bob)
        .json(json!({ "data": exported_payload, "mode": "replace" }))
        .await
        .assert_ok()
        .assert_json_path("imported.habits", 1)
        .assert_json_path("imported.completions", 1)
        .assert_json_path("imported.freezes", 1);

    let bob_after_v2 = app
        .get("/api/dashboard?date=2026-11-10")
        .acting_as(&bob)
        .header("accept", "application/json")
        .await;
    bob_after_v2
        .assert_ok()
        .assert_json_path("habits.0.name", "Treino")
        .assert_json_path("settings.theme", "terracotta");

    let bob_v2_habit_id = bob_after_v2.json()["habits"][0]["id"].as_u64().unwrap();
    assert_ne!(bob_v2_habit_id, alice_habit_id);

    // Alice permanece intacta
    app.get("/api/habits")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json_path("habits.0.id", alice_habit_id);

    Ok(())
}
