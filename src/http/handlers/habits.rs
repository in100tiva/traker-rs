use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::Created;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::Sometimes;
use serde_json::{Value, json};

use crate::domain::schedule::parse_schedule;
use crate::http::handlers::dto::{
    DateQuery, HabitDto, HabitInsightsDto, build_habit_insights, encode_optional_json_value, parse_date_or_today,
    unique_habit_slug, user_today,
};
use crate::models::{Completion, Freeze, Habit, HabitPolicy, ReminderDelivery, User, XpLog};

#[laravel::query]
pub struct HabitsIndexQuery {
    pub archived: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct StoreHabitInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(max_length(1000))]
    pub description: Option<String>,
    #[validate(max_length(16))]
    pub emoji: Option<String>,
    #[validate(max_length(32))]
    pub color: Option<String>,
    #[validate(between(1, 7))]
    pub target_per_week: Option<i32>,
    #[validate(between(1, 1000))]
    pub target_per_day: Option<i32>,
    #[validate(max_length(32))]
    pub unit: Option<String>,
    #[serde(default)]
    pub is_negative: bool,
    #[validate(max_length(64))]
    pub tag: Option<String>,
    pub schedule: Option<i32>,
    #[validate(max_length(64))]
    pub trigger_type: Option<String>,
    pub trigger_value: Option<Value>,
    #[serde(default)]
    pub is_public: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHabitInput {
    #[validate(required, max_length(120))]
    pub name: Sometimes<String>,
    #[validate(max_length(1000))]
    pub description: Sometimes<Option<String>>,
    #[validate(max_length(16))]
    pub emoji: Sometimes<Option<String>>,
    #[validate(required, max_length(32))]
    pub color: Sometimes<String>,
    #[validate(between(1, 7))]
    pub target_per_week: Sometimes<i32>,
    #[validate(between(1, 1000))]
    pub target_per_day: Sometimes<Option<i32>>,
    #[validate(max_length(32))]
    pub unit: Sometimes<Option<String>>,
    pub is_negative: Sometimes<bool>,
    #[validate(max_length(64))]
    pub tag: Sometimes<Option<String>>,
    pub schedule: Sometimes<i32>,
    pub sort_order: Sometimes<i32>,
    #[validate(max_length(64))]
    pub trigger_type: Sometimes<Option<String>>,
    pub trigger_value: Sometimes<Option<Value>>,
    pub is_public: Sometimes<bool>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ReorderHabitsInput {
    pub ordered_ids: Vec<u64>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<HabitsIndexQuery>,
) -> laravel::Result<Json<Value>> {
    let include_archived = query
        .archived
        .as_deref()
        .is_some_and(|v| v.eq_ignore_ascii_case("all") || v.eq_ignore_ascii_case("true"));

    let mut builder = Habit::query().filter(Habit::user_id.eq(user.id));
    if !include_archived {
        builder = builder.filter(Habit::archived_at.is_null());
    }

    let habits = builder
        .order_by(Habit::sort_order.asc())
        .order_by(Habit::id.asc())
        .get()
        .await?;

    let dtos: Vec<HabitDto> = habits.iter().map(HabitDto::from).collect();
    Ok(Json(json!({ "habits": dtos })))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreHabitInput>,
) -> laravel::Result<Created<Value>> {
    let name = form.name.trim().to_owned();
    let slug = unique_habit_slug(user.id, &name, None).await?;
    let color = form
        .color
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .unwrap_or("#22c55e")
        .to_owned();
    let schedule = parse_schedule(form.schedule.unwrap_or(127));
    let target_per_week = form.target_per_week.unwrap_or(7);
    let trigger_value = encode_optional_json_value(form.trigger_value);

    let max_order = Habit::query()
        .filter(Habit::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|h| h.sort_order)
        .max()
        .unwrap_or(-1);

    let habit = create!(Habit {
        user_id: user.id,
        name,
        slug,
        description: form.description,
        emoji: form.emoji,
        color,
        target_per_week,
        target_per_day: form.target_per_day,
        unit: form.unit,
        is_negative: form.is_negative,
        tag: form.tag,
        schedule,
        sort_order: max_order + 1,
        trigger_type: form.trigger_type,
        trigger_value,
        is_public: form.is_public,
        paused_at: None::<String>,
        archived_at: None::<Timestamp>,
    })
    .await?;

    Ok(Created(json!({ "habit": HabitDto::from(habit) })))
}

async fn load_habit_insights(
    user: &User,
    habit: &Habit,
    date_param: Option<&str>,
) -> laravel::Result<HabitInsightsDto> {
    let today = parse_date_or_today(date_param, user)?;

    let completions = Completion::query()
        .filter(Completion::habit_id.eq(habit.id))
        .order_by(Completion::date.desc())
        .get()
        .await?;
    let freezes = Freeze::query()
        .filter(Freeze::habit_id.eq(habit.id))
        .order_by(Freeze::used_at.desc())
        .get()
        .await?;

    let comp_refs: Vec<&Completion> = completions.iter().collect();
    let freeze_refs: Vec<&Freeze> = freezes.iter().collect();
    Ok(build_habit_insights(habit, &comp_refs, &freeze_refs, today))
}

pub async fn show(
    user: Authenticated<User>,
    habit: Habit,
    Query(query): Query<DateQuery>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::view, &habit).await?;
    let insights = load_habit_insights(&user, &habit, query.date.as_deref()).await?;

    Ok(Json(json!({
        "habit": insights.habit.clone(),
        "insights": insights,
    })))
}

pub async fn insights(
    user: Authenticated<User>,
    habit: Habit,
    Query(query): Query<DateQuery>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::view, &habit).await?;
    let payload = load_habit_insights(&user, &habit, query.date.as_deref()).await?;

    Ok(Json(serde_json::to_value(payload)?))
}

pub async fn update_habit(
    user: Authenticated<User>,
    mut habit: Habit,
    Valid(form): Valid<UpdateHabitInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;

    let name = match form.name {
        Sometimes::Present(n) => n.trim().to_owned(),
        Sometimes::Missing => habit.name.clone(),
    };
    let slug = if name != habit.name {
        unique_habit_slug(user.id, &name, Some(habit.id)).await?
    } else {
        habit.slug.clone()
    };

    let description = match form.description {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.description.clone(),
    };
    let emoji = match form.emoji {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.emoji.clone(),
    };
    let color = match form.color {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.color.clone(),
    };
    let target_per_week = match form.target_per_week {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.target_per_week,
    };
    let target_per_day = match form.target_per_day {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.target_per_day,
    };
    let unit = match form.unit {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.unit.clone(),
    };
    let is_negative = match form.is_negative {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.is_negative,
    };
    let tag = match form.tag {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.tag.clone(),
    };
    let schedule = match form.schedule {
        Sometimes::Present(v) => parse_schedule(v),
        Sometimes::Missing => habit.schedule,
    };
    let sort_order = match form.sort_order {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.sort_order,
    };
    let trigger_type = match form.trigger_type {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.trigger_type.clone(),
    };
    let trigger_value = match form.trigger_value {
        Sometimes::Present(v) => encode_optional_json_value(v),
        Sometimes::Missing => habit.trigger_value.clone(),
    };
    let is_public = match form.is_public {
        Sometimes::Present(v) => v,
        Sometimes::Missing => habit.is_public,
    };

    update!(habit {
        name,
        slug,
        description,
        emoji,
        color,
        target_per_week,
        target_per_day,
        unit,
        is_negative,
        tag,
        schedule,
        sort_order,
        trigger_type,
        trigger_value,
        is_public,
    })
    .await?;

    Ok(Json(json!({ "habit": HabitDto::from(habit) })))
}

pub async fn destroy(user: Authenticated<User>, habit: Habit) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::delete, &habit).await?;

    db::transaction(async |_| {
        let habit_id = habit.id;
        Completion::query()
            .filter(Completion::habit_id.eq(habit_id))
            .delete()
            .await?;
        Freeze::query().filter(Freeze::habit_id.eq(habit_id)).delete().await?;
        ReminderDelivery::query()
            .filter(ReminderDelivery::habit_id.eq(habit_id))
            .delete()
            .await?;
        update!(XpLog::query().filter(XpLog::habit_id.eq(habit_id)) {
            habit_id: None::<u64>,
        })
        .await?;
        habit.delete().await?;
        Ok(())
    })
    .await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn reorder(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ReorderHabitsInput>,
) -> laravel::Result<Json<Value>> {
    db::transaction(async |_| {
        let user_habits = Habit::query()
            .filter(Habit::user_id.eq(user.id))
            .order_by(Habit::sort_order.asc())
            .order_by(Habit::id.asc())
            .get()
            .await?;

        let mut by_id: std::collections::HashMap<u64, Habit> = user_habits.into_iter().map(|h| (h.id, h)).collect();

        for id in &form.ordered_ids {
            if !by_id.contains_key(id) {
                laravel::abort!(404, "Hábito não encontrado.");
            }
        }

        let mut next_order = 0i32;
        for id in form.ordered_ids {
            if let Some(mut habit) = by_id.remove(&id) {
                update!(habit { sort_order: next_order }).await?;
                next_order += 1;
            }
        }

        let mut remaining: Vec<Habit> = by_id.into_values().collect();
        remaining.sort_by_key(|h| (h.sort_order, h.id));
        for mut habit in remaining {
            update!(habit { sort_order: next_order }).await?;
            next_order += 1;
        }

        Ok(())
    })
    .await?;

    Ok(Json(json!({ "ok": true })))
}

pub async fn archive(user: Authenticated<User>, mut habit: Habit) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    update!(habit {
        archived_at: Some(laravel::now().timestamp()),
    })
    .await?;
    Ok(Json(json!({ "habit": HabitDto::from(habit) })))
}

pub async fn unarchive(user: Authenticated<User>, mut habit: Habit) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    update!(habit {
        archived_at: None::<Timestamp>,
    })
    .await?;
    Ok(Json(json!({ "habit": HabitDto::from(habit) })))
}

pub async fn pause(user: Authenticated<User>, mut habit: Habit) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    let today = user_today(&user).to_string();
    update!(habit { paused_at: Some(today) }).await?;
    Ok(Json(json!({ "habit": HabitDto::from(habit) })))
}

pub async fn resume(user: Authenticated<User>, mut habit: Habit) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    update!(habit {
        paused_at: None::<String>,
    })
    .await?;
    Ok(Json(json!({ "habit": HabitDto::from(habit) })))
}
