use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::http::handlers::dto::{EventDto, load_gamification_snapshot, load_user_settings_map, user_today};
use crate::models::{Event, User, XpLog};

#[laravel::query]
pub struct EventsQuery {
    pub limit: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreEventInput {
    #[serde(rename = "type", alias = "eventType")]
    #[validate(required, max_length(64))]
    pub event_type: String,
    pub payload: Option<Value>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let today = user_today(&user);
    let settings = load_user_settings_map(user.id).await?;
    let snap = load_gamification_snapshot(user.id, today, &settings, None).await?;

    Ok(Json(json!({
        "xpTotal": snap.xp_total,
        "levelInfo": snap.level_info,
        "recentXp": snap.recent_xp,
        "freezes": snap.freezes,
        "freezesUsedThisMonth": snap.freezes_used_this_month,
        "freezeQuota": snap.freeze_quota,
    })))
}

pub async fn events_index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<EventsQuery>,
) -> laravel::Result<Json<Value>> {
    let limit = query.limit.unwrap_or(200).clamp(1, 2000) as u64;
    let rows = Event::query()
        .filter(Event::user_id.eq(user.id))
        .order_by(Event::id.desc())
        .limit(limit)
        .get()
        .await?;

    let dtos: Vec<EventDto> = rows.iter().map(EventDto::from).collect();
    Ok(Json(json!({ "events": dtos })))
}

pub async fn events_store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreEventInput>,
) -> laravel::Result<Created<Value>> {
    let event_type = form.event_type.trim().to_owned();
    let payload_str = form
        .payload
        .as_ref()
        .filter(|v| !v.is_null())
        .and_then(|v| serde_json::to_string(v).ok());

    let event = db::transaction(async |_| {
        let created = create!(Event {
            user_id: user.id,
            event_type: &event_type,
            payload: payload_str.clone(),
        })
        .await?;

        if event_type == "drop_grant"
            && let Some(payload_val) = &form.payload
            && let Some(bonus_xp) = payload_val
                .get("bonusXp")
                .and_then(Value::as_i64)
                .map(|x| x.clamp(0, 250) as i32)
                .filter(|&x| x > 0)
        {
            let habit_id = payload_val.get("habitId").and_then(Value::as_u64);
            let _ = create!(XpLog {
                user_id: user.id,
                habit_id,
                amount: bonus_xp,
                kind: "drop",
                payload: payload_str.clone(),
            })
            .await?;
        }

        Ok(created)
    })
    .await?;

    Ok(Created(json!({ "event": EventDto::from(&event) })))
}
