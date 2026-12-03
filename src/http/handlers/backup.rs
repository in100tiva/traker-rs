use std::collections::{BTreeSet, HashMap};

use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::domain::schedule::parse_schedule;
use crate::domain::streak::slugify_habit_name;
use crate::domain::streak_freeze;
use crate::http::handlers::dto::{
    CompletionDto, EventDto, FreezeDto, HabitDto, XpLogDto, encode_optional_json_value, load_user_settings_map,
    parse_date_field,
};
use crate::http::handlers::settings::{serialize_setting_value, upsert_setting};
use crate::models::{Completion, Event, Freeze, Habit, ReminderDelivery, Setting, User, XpLog};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportWrapper {
    pub data: Option<Value>,
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BackupPayloadInput {
    pub version: Option<i64>,
    #[serde(default)]
    pub habits: Vec<ImportHabit>,
    #[serde(default)]
    pub completions: Vec<ImportCompletion>,
    pub settings: Option<Value>,
    #[serde(default, alias = "xp_log")]
    pub xp_log: Vec<ImportXpLog>,
    #[serde(default)]
    pub events: Vec<ImportEvent>,
    #[serde(default)]
    pub freezes: Vec<ImportFreeze>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportHabit {
    pub id: Option<Value>,
    pub name: String,
    pub slug: Option<String>,
    pub description: Option<String>,
    pub emoji: Option<String>,
    pub color: Option<String>,
    #[serde(alias = "target_per_week")]
    pub target_per_week: Option<i32>,
    #[serde(alias = "target_per_day")]
    pub target_per_day: Option<i32>,
    pub unit: Option<String>,
    #[serde(default, alias = "is_negative")]
    pub is_negative: bool,
    pub tag: Option<String>,
    pub schedule: Option<i32>,
    #[serde(alias = "sort_order")]
    pub sort_order: Option<i32>,
    #[serde(alias = "trigger_type")]
    pub trigger_type: Option<String>,
    #[serde(alias = "trigger_value")]
    pub trigger_value: Option<Value>,
    #[serde(default, alias = "is_public")]
    pub is_public: bool,
    #[serde(alias = "paused_at")]
    pub paused_at: Option<String>,
    #[serde(alias = "archived_at")]
    pub archived_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportCompletion {
    #[serde(alias = "habit_id")]
    pub habit_id: Value,
    pub date: String,
    pub count: Option<i32>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportXpLog {
    #[serde(alias = "habit_id")]
    pub habit_id: Option<Value>,
    pub amount: i32,
    pub kind: String,
    pub payload: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportEvent {
    #[serde(rename = "type", alias = "eventType", alias = "event_type")]
    pub event_type: String,
    pub payload: Option<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ImportFreeze {
    #[serde(alias = "habit_id")]
    pub habit_id: Value,
    #[serde(alias = "used_at", alias = "date")]
    pub used_at: String,
    #[serde(alias = "month_key")]
    pub month_key: Option<String>,
    pub reason: Option<String>,
}

pub async fn export(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let habits = Habit::query()
        .filter(Habit::user_id.eq(user.id))
        .order_by(Habit::sort_order.asc())
        .order_by(Habit::id.asc())
        .get()
        .await?;

    let completions = Completion::query()
        .filter(Completion::user_id.eq(user.id))
        .order_by(Completion::date.asc())
        .order_by(Completion::id.asc())
        .get()
        .await?;

    let settings = load_user_settings_map(user.id).await?;

    let xp_log = XpLog::query()
        .filter(XpLog::user_id.eq(user.id))
        .order_by(XpLog::id.asc())
        .get()
        .await?;

    let events = Event::query()
        .filter(Event::user_id.eq(user.id))
        .order_by(Event::id.asc())
        .get()
        .await?;

    let freezes = Freeze::query()
        .filter(Freeze::user_id.eq(user.id))
        .order_by(Freeze::used_at.asc())
        .order_by(Freeze::id.asc())
        .get()
        .await?;

    let habit_dtos: Vec<HabitDto> = habits.iter().map(HabitDto::from).collect();
    let completion_dtos: Vec<CompletionDto> = completions.iter().map(CompletionDto::from).collect();
    let xp_dtos: Vec<XpLogDto> = xp_log.iter().map(XpLogDto::from).collect();
    let event_dtos: Vec<EventDto> = events.iter().map(EventDto::from).collect();
    let freeze_dtos: Vec<FreezeDto> = freezes.iter().map(FreezeDto::from).collect();

    Ok(Json(json!({
        "version": 2,
        "exportedAt": laravel::now().timestamp(),
        "habits": habit_dtos,
        "completions": completion_dtos,
        "settings": settings,
        "xpLog": xp_dtos,
        "events": event_dtos,
        "freezes": freeze_dtos,
    })))
}

pub async fn import(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Json<Value>> {
    let raw_body: Value = request.json()?;

    let (payload_val, mode) = if raw_body.get("data").is_some() {
        let wrapper: ImportWrapper = match serde_json::from_value(raw_body) {
            Ok(w) => w,
            Err(_) => invalid!(data => "Formato de payload de importação inválido."),
        };
        let data = wrapper.data.unwrap_or(Value::Null);
        let mode = wrapper.mode.unwrap_or_else(|| "replace".to_owned());
        (data, mode)
    } else {
        let mode = raw_body
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("replace")
            .to_owned();
        (raw_body, mode)
    };

    if mode != "replace" && mode != "merge" {
        invalid!(mode => "Modo de importação inválido; use 'replace' ou 'merge'.");
    }

    let payload: BackupPayloadInput = match serde_json::from_value(payload_val) {
        Ok(p) => p,
        Err(err) => invalid!(data => format!("Estrutura de backup inválida: {err}")),
    };

    match payload.version {
        Some(1) | Some(2) => {}
        _ => invalid!(data => "Versão de backup não suportada (aceito: v1 ou v2)."),
    }

    let settings_entries = extract_settings_entries(payload.settings)?;

    let (habits_n, completions_n, settings_n, xp_n, events_n, freezes_n) = db::transaction(async |_| {
        if mode == "replace" {
            Completion::query()
                .filter(Completion::user_id.eq(user.id))
                .delete()
                .await?;
            Freeze::query().filter(Freeze::user_id.eq(user.id)).delete().await?;
            XpLog::query().filter(XpLog::user_id.eq(user.id)).delete().await?;
            Event::query().filter(Event::user_id.eq(user.id)).delete().await?;
            Setting::query().filter(Setting::user_id.eq(user.id)).delete().await?;
            ReminderDelivery::query()
                .filter(ReminderDelivery::user_id.eq(user.id))
                .delete()
                .await?;
            Habit::query().filter(Habit::user_id.eq(user.id)).delete().await?;
        }

        let existing_habits = Habit::query().filter(Habit::user_id.eq(user.id)).get().await?;
        let mut used_slugs: BTreeSet<String> = existing_habits.iter().map(|h| h.slug.clone()).collect();
        let mut next_sort = existing_habits.iter().map(|h| h.sort_order).max().unwrap_or(-1) + 1;

        let mut id_map: HashMap<String, u64> = HashMap::new();
        let mut habits_count = 0usize;

        for item in payload.habits {
            let name = item.name.trim().to_owned();
            if name.is_empty() {
                invalid!(data => "Hábito importado precisa de um nome.");
            }

            let base_slug = item
                .slug
                .as_deref()
                .map(slugify_habit_name)
                .unwrap_or_else(|| slugify_habit_name(&name));
            let slug = alloc_unique_slug(&mut used_slugs, &base_slug);

            let paused_at = match item.paused_at.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(raw) => Some(parse_date_field(raw, "data")?.to_string()),
                None => None,
            };

            let archived_at = match item.archived_at.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(raw) => Some(parse_archived_timestamp(raw)?),
                None => None,
            };

            let sort_order = item.sort_order.unwrap_or_else(|| {
                let s = next_sort;
                next_sort += 1;
                s
            });

            let color = item
                .color
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .unwrap_or("#22c55e")
                .to_owned();

            let created = create!(Habit {
                user_id: user.id,
                name,
                slug,
                description: item.description,
                emoji: item.emoji,
                color,
                target_per_week: item.target_per_week.unwrap_or(7).clamp(1, 7),
                target_per_day: item.target_per_day.filter(|&v| v > 0),
                unit: item.unit,
                is_negative: item.is_negative,
                tag: item.tag,
                schedule: parse_schedule(item.schedule.unwrap_or(127)),
                sort_order,
                trigger_type: item.trigger_type,
                trigger_value: encode_optional_json_value(item.trigger_value),
                is_public: item.is_public,
                paused_at,
                archived_at,
            })
            .await?;

            if let Some(old_key) = item.id.as_ref().and_then(id_value_key) {
                id_map.insert(old_key, created.id);
            }
            habits_count += 1;
        }

        let mut completions_count = 0usize;
        for item in payload.completions {
            let Some(old_key) = id_value_key(&item.habit_id) else {
                continue;
            };
            let Some(&new_habit_id) = id_map.get(&old_key) else {
                continue;
            };
            let date_str = parse_date_field(&item.date, "data")?.to_string();
            let count = item.count.unwrap_or(1).max(0);
            let note = item.note.filter(|n| !n.trim().is_empty());

            if count == 0 && note.is_none() {
                continue;
            }

            let existing = Completion::query()
                .filter(Completion::habit_id.eq(new_habit_id))
                .filter(Completion::date.eq(&date_str))
                .exists()
                .await?;
            if existing {
                continue;
            }

            let _ = create!(Completion {
                habit_id: new_habit_id,
                user_id: user.id,
                date: date_str,
                count,
                note,
            })
            .await?;
            completions_count += 1;
        }

        let mut settings_count = 0usize;
        for (key, value) in &settings_entries {
            upsert_setting(user.id, key, value).await?;
            settings_count += 1;
        }

        let mut xp_count = 0usize;
        for item in payload.xp_log {
            let kind = item.kind.trim();
            if kind.is_empty() {
                continue;
            }
            let mapped_habit = item
                .habit_id
                .as_ref()
                .and_then(id_value_key)
                .and_then(|k| id_map.get(&k).copied());

            let _ = create!(XpLog {
                user_id: user.id,
                habit_id: mapped_habit,
                amount: item.amount,
                kind,
                payload: encode_optional_json_value(item.payload),
            })
            .await?;
            xp_count += 1;
        }

        let mut events_count = 0usize;
        for item in payload.events {
            let event_type = item.event_type.trim();
            if event_type.is_empty() {
                continue;
            }
            let _ = create!(Event {
                user_id: user.id,
                event_type,
                payload: encode_optional_json_value(item.payload),
            })
            .await?;
            events_count += 1;
        }

        let mut freezes_count = 0usize;
        for item in payload.freezes {
            let Some(old_key) = id_value_key(&item.habit_id) else {
                continue;
            };
            let Some(&new_habit_id) = id_map.get(&old_key) else {
                continue;
            };
            let used_date = parse_date_field(&item.used_at, "data")?;
            let used_at = used_date.to_string();
            let month_key = item
                .month_key
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| streak_freeze::month_key(used_date));

            let already = Freeze::query()
                .filter(Freeze::habit_id.eq(new_habit_id))
                .filter(Freeze::used_at.eq(&used_at))
                .exists()
                .await?;
            if already {
                continue;
            }

            let _ = create!(Freeze {
                user_id: user.id,
                habit_id: new_habit_id,
                used_at,
                month_key,
                reason: item.reason.filter(|r| !r.trim().is_empty()),
            })
            .await?;
            freezes_count += 1;
        }

        Ok((
            habits_count,
            completions_count,
            settings_count,
            xp_count,
            events_count,
            freezes_count,
        ))
    })
    .await?;

    Ok(Json(json!({
        "imported": {
            "habits": habits_n,
            "completions": completions_n,
            "settings": settings_n,
            "xpLog": xp_n,
            "events": events_n,
            "freezes": freezes_n,
        }
    })))
}

fn id_value_key(val: &Value) -> Option<String> {
    match val {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn alloc_unique_slug(used: &mut BTreeSet<String>, base: &str) -> String {
    if used.insert(base.to_owned()) {
        return base.to_owned();
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

fn parse_archived_timestamp(raw: &str) -> laravel::Result<Timestamp> {
    if let Ok(ts) = raw.parse::<Timestamp>() {
        return Ok(ts);
    }
    if let Ok(d) = raw.parse::<Date>() {
        return match d.at(0, 0, 0, 0).in_tz("UTC") {
            Ok(z) => Ok(z.timestamp()),
            Err(_) => invalid!(data => "Data de arquivamento inválida no backup."),
        };
    }
    invalid!(data => "Timestamp archivedAt inválido no backup.");
}

fn extract_settings_entries(raw: Option<Value>) -> laravel::Result<Vec<(String, String)>> {
    let Some(val) = raw else {
        return Ok(Vec::new());
    };
    if val.is_null() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let key = k.trim();
                if !key.is_empty() {
                    out.push((key.to_owned(), serialize_setting_value(v)));
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                let Some(key) = item
                    .get("key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let value = item.get("value").cloned().unwrap_or(Value::Null);
                out.push((key.to_owned(), serialize_setting_value(value)));
            }
        }
        _ => invalid!(data => "Campo 'settings' inválido no backup."),
    }

    Ok(out)
}
