use app::models::{ApiToken, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use sha2::{Digest, Sha256};

#[laravel::test]
async fn pat_tokens_and_v1_api_authenticate_check_in_and_revoke(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let alice = User::factory().create().await?;
    let bob = User::factory().create().await?;

    // Sem token ou token inválido -> 401
    app.get("/api/v1/habits").await.assert_unauthorized();
    app.get("/api/v1/habits")
        .token("trk_invalido_12345")
        .await
        .assert_unauthorized();

    // Token expirado -> 401
    let expired_plain = "trk_expired_token_1234567890";
    create!(ApiToken {
        user_id: alice.id,
        name: "Expirado",
        token_hash: hex::encode(Sha256::digest(expired_plain.as_bytes())),
        last_used_at: None::<Timestamp>,
        expires_at: Some(laravel::now().timestamp().minus(1.hour())),
    })
    .await?;

    app.get("/api/v1/habits")
        .token(expired_plain)
        .await
        .assert_unauthorized();

    // Cria hábito para Alice
    let created_habit = app
        .post("/api/habits")
        .acting_as(&alice)
        .json(json!({
            "name": "Beber água",
            "emoji": "💧",
            "targetPerDay": 8,
            "isPublic": true
        }))
        .await;
    created_habit.assert_created();
    let habit_id = created_habit.json()["habit"]["id"].as_u64().unwrap();

    // Emite PAT via sessão
    let token_res = app
        .post("/api/tokens")
        .acting_as(&alice)
        .json(json!({ "name": "Raycast Desktop" }))
        .await;
    token_res.assert_created();
    let token_id = token_res.json()["token"]["id"].as_u64().unwrap();
    let plain_token = token_res.json()["plainTextToken"].as_str().unwrap().to_owned();
    assert!(plain_token.starts_with("trk_"));
    token_res.assert_json_missing_path("token.tokenHash");

    // GET /api/tokens nunca expõe hash
    let list_res = app
        .get("/api/tokens")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    list_res.assert_ok().assert_json_missing_path("tokens.0.tokenHash");

    // Stateless GET /api/v1/habits autentica via Bearer
    app.get("/api/v1/habits")
        .token(&plain_token)
        .await
        .assert_ok()
        .assert_json_count_at("habits", 1)
        .assert_json_path("habits.0.id", habit_id);

    // Check-in idempotente sem count explícito
    app.post(format!("/api/v1/habits/{habit_id}/check-in"))
        .token(&plain_token)
        .json(json!({ "note": "via CLI" }))
        .await
        .assert_ok()
        .assert_json_path("habitId", habit_id)
        .assert_json_path("date", "2026-11-10")
        .assert_json_path("count", 1)
        .assert_json_path("currentStreak", 1)
        .assert_json_path("xpDelta", 10);

    app.post(format!("/api/v1/habits/{habit_id}/check-in"))
        .token(&plain_token)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("count", 1)
        .assert_json_path("xpDelta", 0);

    // Check-in com count explícito
    app.post(format!("/api/v1/habits/{habit_id}/check-in"))
        .token(&plain_token)
        .json(json!({ "date": "2026-11-10", "count": 5 }))
        .await
        .assert_ok()
        .assert_json_path("count", 5);

    // Streak endpoint
    app.get(format!("/api/v1/habits/{habit_id}/streak"))
        .token(&plain_token)
        .await
        .assert_ok()
        .assert_json_path("habitId", habit_id)
        .assert_json_path("currentStreak", 1)
        .assert_json_path("isCompletedToday", true)
        .assert_json_path("lastCompletionDate", "2026-11-10");

    // Token atualizado com lastUsedAt
    let after_use = app
        .get("/api/tokens")
        .acting_as(&alice)
        .header("accept", "application/json")
        .await;
    after_use
        .assert_ok()
        .assert_json_path_where("tokens.0.lastUsedAt", |ts: Option<String>| ts.is_some());

    // Bob não pode usar nem revogar token/hábito da Alice
    let bob_token_res = app
        .post("/api/tokens")
        .acting_as(&bob)
        .json(json!({ "name": "Bob CLI" }))
        .await;
    bob_token_res.assert_created();
    let bob_plain = bob_token_res.json()["plainTextToken"].as_str().unwrap().to_owned();

    app.post(format!("/api/v1/habits/{habit_id}/check-in"))
        .token(&bob_plain)
        .json(json!({}))
        .await
        .assert_not_found();

    app.delete(format!("/api/tokens/{token_id}"))
        .acting_as(&bob)
        .header("accept", "application/json")
        .await
        .assert_not_found();

    // Revogação por Alice invalida imediatamente o token
    app.delete(format!("/api/tokens/{token_id}"))
        .acting_as(&alice)
        .header("accept", "application/json")
        .await
        .assert_ok()
        .assert_json(json!({ "ok": true }));

    app.get("/api/v1/habits")
        .token(&plain_token)
        .await
        .assert_unauthorized();

    Ok(())
}
