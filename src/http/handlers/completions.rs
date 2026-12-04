use laravel::auth::Authenticated;
use laravel::db;
use laravel::http::Created;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::domain::{gamification, streak, streak_freeze};
use crate::http::handlers::dto::{
    CompletionDto, FreezeDto, build_habit_indexes, load_gamification_snapshot, load_user_settings_map,
    parse_date_field, tier_from_settings, user_today,
};
use crate::models::{Completion, Event, Freeze, Habit, HabitPolicy, User, XpLog};

#[laravel::query]
pub struct CompletionsQuery {
    pub from: Option<String>,
    pub to: Option<String>,
    #[serde(alias = "habitId")]
    pub habit_id: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct ToggleInput {
    #[validate(required)]
    pub date: String,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct IncrementInput {
    #[validate(required)]
    pub date: String,
    #[validate(between(-1000, 1000))]
    pub delta: Option<i32>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    #[validate(required)]
    pub date: String,
    #[validate(max_length(1000))]
    pub note: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
#[serde(rename_all = "camelCase")]
pub struct StoreFreezeInput {
    #[validate(min_value(1))]
    pub habit_id: u64,
    #[validate(required)]
    pub date: String,
    #[validate(max_length(255))]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckInOutcome {
    pub completed: bool,
    pub count: i32,
    pub xp_delta: i32,
    pub completion: Option<CompletionDto>,
    pub current_streak: i32,
    pub longest_streak: i32,
    pub newly_reached_milestone: Option<i32>,
}

pub enum CompletionMutation {
    Toggle,
    Increment(i32),
    CheckIn {
        explicit_count: Option<i32>,
        note: Option<String>,
    },
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<CompletionsQuery>,
) -> laravel::Result<Json<Value>> {
    let mut builder = Completion::query().filter(Completion::user_id.eq(user.id));

    if let Some(from_raw) = query.from.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let from_date = parse_date_field(from_raw, "from")?;
        builder = builder.filter(Completion::date.ge(from_date.to_string()));
    }

    if let Some(to_raw) = query.to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let to_date = parse_date_field(to_raw, "to")?;
        builder = builder.filter(Completion::date.le(to_date.to_string()));
    }

    if let Some(habit_id) = query.habit_id {
        builder = builder.filter(Completion::habit_id.eq(habit_id));
    }

    let rows = builder
        .order_by(Completion::date.asc())
        .order_by(Completion::id.asc())
        .get()
        .await?;

    let dtos: Vec<CompletionDto> = rows.iter().map(CompletionDto::from).collect();
    Ok(Json(json!({ "completions": dtos })))
}

pub async fn toggle(
    user: Authenticated<User>,
    habit: Habit,
    Valid(form): Valid<ToggleInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    let date = parse_date_field(&form.date, "date")?;
    let outcome = mutate_completion(&user, &habit, date, CompletionMutation::Toggle).await?;
    Ok(Json(serde_json::to_value(outcome)?))
}

pub async fn increment(
    user: Authenticated<User>,
    habit: Habit,
    Valid(form): Valid<IncrementInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    let date = parse_date_field(&form.date, "date")?;
    let delta = form.delta.unwrap_or(1);
    let outcome = mutate_completion(&user, &habit, date, CompletionMutation::Increment(delta)).await?;
    Ok(Json(serde_json::to_value(outcome)?))
}

pub async fn set_note(
    user: Authenticated<User>,
    habit: Habit,
    Valid(form): Valid<NoteInput>,
) -> laravel::Result<Json<Value>> {
    user.authorize(HabitPolicy::update, &habit).await?;
    let date = parse_date_field(&form.date, "date")?;
    let date_str = date.to_string();
    let note = form.note.filter(|s| !s.trim().is_empty());

    let existing = Completion::query()
        .filter(Completion::habit_id.eq(habit.id))
        .filter(Completion::date.eq(&date_str))
        .first()
        .await?;

    let saved = match existing {
        Some(mut row) => {
            update!(row { note }).await?;
            row
        }
        None => {
            create!(Completion {
                habit_id: habit.id,
                user_id: user.id,
                date: date_str,
                count: 0,
                note,
            })
            .await?
        }
    };

    Ok(Json(json!({ "completion": CompletionDto::from(&saved) })))
}

pub async fn list_freezes(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let today = user_today(&user);
    let settings = load_user_settings_map(user.id).await?;
    let snap = load_gamification_snapshot(user.id, today, &settings, None).await?;

    Ok(Json(json!({
        "freezes": snap.freezes,
        "freezesUsedThisMonth": snap.freezes_used_this_month,
        "freezeQuota": snap.freeze_quota,
    })))
}

pub async fn store_freeze(
    user: Authenticated<User>,
    Valid(form): Valid<StoreFreezeInput>,
) -> laravel::Result<Created<Value>> {
    let habit = Habit::find_or_fail(form.habit_id).await?;
    user.authorize(HabitPolicy::update, &habit).await?;

    let date = parse_date_field(&form.date, "date")?;
    let date_str = date.to_string();
    let month_key = streak_freeze::month_key(date);
    let reason = form.reason.filter(|s| !s.trim().is_empty());

    let (freeze, remaining_quota) = db::transaction(async |_| {
        let settings = load_user_settings_map(user.id).await?;
        let quota_limit = streak_freeze::quota_for(tier_from_settings(&settings));
        let used_in_month = Freeze::query()
            .filter(Freeze::user_id.eq(user.id))
            .filter(Freeze::month_key.eq(&month_key))
            .count()
            .await? as i32;

        if used_in_month >= quota_limit {
            invalid!(date => "Você já atingiu a cota mensal de proteção de sequência.");
        }

        let already = Freeze::query()
            .filter(Freeze::habit_id.eq(habit.id))
            .filter(Freeze::used_at.eq(&date_str))
            .exists()
            .await?;
        if already {
            invalid!(date => "Este hábito já possui proteção registrada para esta data.");
        }

        let created = match create!(Freeze {
            user_id: user.id,
            habit_id: habit.id,
            used_at: &date_str,
            month_key: &month_key,
            reason,
        })
        .await
        {
            Ok(row) => row,
            Err(err) if db::is_unique_violation(&err) => {
                invalid!(date => "Este hábito já possui proteção registrada para esta data.");
            }
            Err(err) => return Err(err),
        };

        let _ = create!(Event {
            user_id: user.id,
            event_type: "freeze_used",
            payload: Some(
                json!({
                    "habitId": habit.id,
                    "date": date_str,
                    "monthKey": month_key,
                })
                .to_string(),
            ),
        })
        .await?;

        let remaining = (quota_limit - used_in_month - 1).max(0);
        Ok((created, remaining))
    })
    .await?;

    Ok(Created(json!({
        "freeze": FreezeDto::from(&freeze),
        "remainingQuota": remaining_quota,
    })))
}

pub async fn mutate_completion(
    user: &User,
    habit: &Habit,
    date: Date,
    mode: CompletionMutation,
) -> laravel::Result<CheckInOutcome> {
    let date_str = date.to_string();
    let ref_today = user_today(user).max(date);

    db::transaction(async |_| {
        let mut completions = Completion::query()
            .filter(Completion::habit_id.eq(habit.id))
            .get()
            .await?;
        let freezes = Freeze::query().filter(Freeze::habit_id.eq(habit.id)).get().await?;

        let had_positive_ever = completions.iter().any(|c| c.count > 0);
        let existing_idx = completions.iter().position(|c| c.date == date_str);
        let prev_count = existing_idx.map(|i| completions[i].count).unwrap_or(0);
        let was_completed = prev_count > 0;

        let comp_refs_before: Vec<&Completion> = completions.iter().collect();
        let freeze_refs: Vec<&Freeze> = freezes.iter().collect();
        let before_idx = build_habit_indexes(habit, &comp_refs_before, &freeze_refs);
        let streak_before = streak::calculate_current_streak(
            &before_idx.successful,
            before_idx.rule.target_per_week,
            ref_today,
            before_idx.rule.schedule,
            before_idx.rule.paused_at,
        );

        let (new_count, next_note_override, is_increment_like) = match mode {
            CompletionMutation::Toggle => (if was_completed { 0 } else { 1 }, None, false),
            CompletionMutation::Increment(delta) => ((prev_count + delta).max(0), None, true),
            CompletionMutation::CheckIn { explicit_count, note } => {
                let count = match explicit_count {
                    Some(c) => c.max(0),
                    None => prev_count.max(1),
                };
                let normalized_note = note.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
                let changed_count = count != prev_count;
                (count, normalized_note.map(Some), changed_count)
            }
        };

        let result_completion: Option<Completion> = match existing_idx {
            Some(idx) => {
                let mut row = completions.remove(idx);
                let final_note = match next_note_override {
                    Some(n) => n,
                    None => row.note.clone(),
                };
                if new_count == 0 && final_note.as_deref().is_none_or(|n| n.trim().is_empty()) {
                    row.delete().await?;
                    None
                } else {
                    update!(row {
                        count: new_count,
                        note: final_note,
                    })
                    .await?;
                    completions.push(row.clone());
                    Some(row)
                }
            }
            None => {
                let final_note = next_note_override.flatten();
                if new_count > 0 || final_note.is_some() {
                    let row = create!(Completion {
                        habit_id: habit.id,
                        user_id: user.id,
                        date: &date_str,
                        count: new_count,
                        note: final_note,
                    })
                    .await?;
                    completions.push(row.clone());
                    Some(row)
                } else {
                    None
                }
            }
        };

        let completed = new_count > 0;
        let comp_refs_after: Vec<&Completion> = completions.iter().collect();
        let after_idx = build_habit_indexes(habit, &comp_refs_after, &freeze_refs);
        let current_streak = streak::calculate_current_streak(
            &after_idx.successful,
            after_idx.rule.target_per_week,
            ref_today,
            after_idx.rule.schedule,
            after_idx.rule.paused_at,
        );
        let longest_streak = streak::calculate_longest_streak(
            &after_idx.successful,
            after_idx.rule.target_per_week,
            after_idx.rule.schedule,
        );

        let newly_reached_milestone = if completed && !was_completed {
            streak::newly_reached_milestone(streak_before, current_streak)
        } else {
            None
        };

        let mut xp_delta = 0i32;

        if completed && !was_completed {
            let habit_xp_logs = XpLog::query()
                .filter(XpLog::user_id.eq(user.id))
                .filter(XpLog::habit_id.eq(habit.id))
                .get()
                .await?;

            let already_rewarded_date = habit_xp_logs.iter().any(|log| {
                log.kind == "completion"
                    && log
                        .payload
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<Value>(s).ok())
                        .and_then(|v| v.get("date").and_then(Value::as_str).map(str::to_owned))
                        .as_deref()
                        == Some(date_str.as_str())
            });

            if !already_rewarded_date {
                let check_xp = gamification::xp_for_completion(current_streak, new_count);
                if check_xp > 0 {
                    let _ = create!(XpLog {
                        user_id: user.id,
                        habit_id: Some(habit.id),
                        amount: check_xp,
                        kind: "completion",
                        payload: Some(
                            json!({
                                "habitId": habit.id,
                                "date": date_str,
                                "streak": current_streak,
                            })
                            .to_string(),
                        ),
                    })
                    .await?;
                    xp_delta += check_xp;
                }
            }

            if let Some(milestone) = newly_reached_milestone {
                let already_milestone = habit_xp_logs.iter().any(|log| {
                    log.kind == "milestone"
                        && log
                            .payload
                            .as_deref()
                            .and_then(|s| serde_json::from_str::<Value>(s).ok())
                            .and_then(|v| v.get("milestone").and_then(Value::as_i64))
                            == Some(i64::from(milestone))
                });

                if !already_milestone {
                    let milestone_xp = gamification::xp_for_milestone(milestone);
                    if milestone_xp > 0 {
                        let _ = create!(XpLog {
                            user_id: user.id,
                            habit_id: Some(habit.id),
                            amount: milestone_xp,
                            kind: "milestone",
                            payload: Some(
                                json!({
                                    "habitId": habit.id,
                                    "milestone": milestone,
                                    "date": date_str,
                                })
                                .to_string(),
                            ),
                        })
                        .await?;
                        xp_delta += milestone_xp;
                    }

                    let _ = create!(Event {
                        user_id: user.id,
                        event_type: "milestone_reached",
                        payload: Some(
                            json!({
                                "habitId": habit.id,
                                "milestone": milestone,
                                "date": date_str,
                            })
                            .to_string(),
                        ),
                    })
                    .await?;
                }
            }

            if !had_positive_ever
                && !Event::query()
                    .filter(Event::user_id.eq(user.id))
                    .filter(Event::event_type.eq("activation"))
                    .exists()
                    .await?
            {
                let _ = create!(Event {
                    user_id: user.id,
                    event_type: "activation",
                    payload: Some(
                        json!({
                            "habitId": habit.id,
                            "date": date_str,
                        })
                        .to_string(),
                    ),
                })
                .await?;
            }
        }

        if completed != was_completed || is_increment_like {
            let event_type = if completed { "habit_check" } else { "habit_uncheck" };
            let _ = create!(Event {
                user_id: user.id,
                event_type,
                payload: Some(
                    json!({
                        "habitId": habit.id,
                        "date": date_str,
                        "count": new_count,
                    })
                    .to_string(),
                ),
            })
            .await?;
        }

        Ok(CheckInOutcome {
            completed,
            count: new_count,
            xp_delta,
            completion: result_completion.as_ref().map(CompletionDto::from),
            current_streak,
            longest_streak,
            newly_reached_milestone,
        })
    })
    .await
}
