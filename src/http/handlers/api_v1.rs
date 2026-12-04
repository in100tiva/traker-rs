use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::handlers::completions::{CompletionMutation, mutate_completion};
use crate::http::handlers::dto::{DateQuery, compute_habit_stats, parse_date_or_today, user_today};
use crate::models::{Completion, Freeze, Habit, HabitPolicy, User};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct V1HabitSummaryDto {
    id: u64,
    name: String,
    slug: String,
    emoji: Option<String>,
    color: String,
    target_per_week: i32,
    target_per_day: Option<i32>,
    is_negative: bool,
    schedule: i32,
    is_public: bool,
    current_streak: i32,
    longest_streak: i32,
    weekly_goal_streak: i32,
    weekly_count: i32,
    is_completed_today: bool,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct CheckInInput {
    pub date: Option<String>,
    #[validate(between(0, 1000))]
    pub count: Option<i32>,
    #[validate(max_length(1000))]
    pub note: Option<String>,
}

pub async fn habits_index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<DateQuery>,
) -> laravel::Result<Json<Value>> {
    let today = parse_date_or_today(query.date.as_deref(), &user)?;

    let habits = Habit::query()
        .filter(Habit::user_id.eq(user.id))
        .filter(Habit::archived_at.is_null())
        .order_by(Habit::sort_order.asc())
        .order_by(Habit::id.asc())
        .get()
        .await?;

    let completions = Completion::query()
        .filter(Completion::user_id.eq(user.id))
        .get()
        .await?;
    let freezes = Freeze::query().filter(Freeze::user_id.eq(user.id)).get().await?;

    let mut comps_by_habit: HashMap<u64, Vec<&Completion>> = HashMap::new();
    for c in &completions {
        comps_by_habit.entry(c.habit_id).or_default().push(c);
    }

    let mut freezes_by_habit: HashMap<u64, Vec<&Freeze>> = HashMap::new();
    for f in &freezes {
        freezes_by_habit.entry(f.habit_id).or_default().push(f);
    }

    let summaries: Vec<V1HabitSummaryDto> = habits
        .iter()
        .map(|habit| {
            let h_comps = comps_by_habit.get(&habit.id).map(Vec::as_slice).unwrap_or(&[]);
            let h_freezes = freezes_by_habit.get(&habit.id).map(Vec::as_slice).unwrap_or(&[]);
            let (stats, _) = compute_habit_stats(habit, h_comps, h_freezes, today);

            V1HabitSummaryDto {
                id: stats.habit.id,
                name: stats.habit.name,
                slug: stats.habit.slug,
                emoji: stats.habit.emoji,
                color: stats.habit.color,
                target_per_week: stats.habit.target_per_week,
                target_per_day: stats.habit.target_per_day,
                is_negative: stats.habit.is_negative,
                schedule: stats.habit.schedule,
                is_public: stats.habit.is_public,
                current_streak: stats.current_streak,
                longest_streak: stats.longest_streak,
                weekly_goal_streak: stats.weekly_goal_streak,
                weekly_count: stats.weekly_count,
                is_completed_today: stats.is_completed_today,
            }
        })
        .collect();

    Ok(Json(json!({ "habits": summaries })))
}

pub async fn check_in(
    user: Authenticated<User>,
    habit: Habit,
    Valid(form): Valid<CheckInInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    let date = parse_date_or_today(form.date.as_deref(), &user)?;

    let outcome = mutate_completion(
        &user,
        &habit,
        date,
        CompletionMutation::CheckIn {
            explicit_count: form.count,
            note: form.note,
        },
    )
    .await?;

    Ok(Json(json!({
        "habitId": habit.id,
        "date": date.to_string(),
        "count": outcome.count,
        "currentStreak": outcome.current_streak,
        "longestStreak": outcome.longest_streak,
        "xpDelta": outcome.xp_delta,
    })))
}

pub async fn habit_streak(
    user: Authenticated<User>,
    habit: Habit,
    Query(query): Query<DateQuery>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::view, &habit).await?;
    let today = match query.date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(_) => parse_date_or_today(query.date.as_deref(), &user)?,
        None => user_today(&user),
    };

    let completions = Completion::query()
        .filter(Completion::habit_id.eq(habit.id))
        .get()
        .await?;
    let freezes = Freeze::query().filter(Freeze::habit_id.eq(habit.id)).get().await?;

    let comp_refs: Vec<&Completion> = completions.iter().collect();
    let freeze_refs: Vec<&Freeze> = freezes.iter().collect();
    let (stats, _) = compute_habit_stats(&habit, &comp_refs, &freeze_refs, today);

    Ok(Json(json!({
        "habitId": habit.id,
        "slug": habit.slug,
        "name": habit.name,
        "currentStreak": stats.current_streak,
        "longestStreak": stats.longest_streak,
        "weeklyGoalStreak": stats.weekly_goal_streak,
        "isCompletedToday": stats.is_completed_today,
        "lastCompletionDate": stats.last_completion_date,
    })))
}
