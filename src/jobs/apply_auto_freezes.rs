use std::collections::HashMap;

use laravel::db;
use laravel::model::create;
use laravel::queue::{Queueable, job};
use serde_json::json;

use crate::domain::{schedule, streak, streak_freeze};
use crate::http::handlers::dto::{
    build_habit_indexes, habit_rule, load_user_settings_map, tier_from_settings, user_today,
};
use crate::jobs::read_automation_settings;
use crate::models::{Completion, Event, Freeze, Habit, User};

#[derive(Queueable)]
pub struct ApplyAutoFreezes;

#[job]
impl ApplyAutoFreezes {
    async fn handle(self) -> laravel::Result<()> {
        let users = User::all().await?;

        for user in users {
            let settings = load_user_settings_map(user.id).await?;
            if !read_automation_settings(&settings).auto_freeze_enabled {
                continue;
            }

            let today = user_today(&user);
            let tier = tier_from_settings(&settings).to_owned();

            db::transaction(async |_| {
                let habits = Habit::query()
                    .filter(Habit::user_id.eq(user.id))
                    .filter(Habit::archived_at.is_null())
                    .filter(Habit::paused_at.is_null())
                    .order_by(Habit::sort_order.asc())
                    .order_by(Habit::id.asc())
                    .get()
                    .await?;

                if habits.is_empty() {
                    return Ok(());
                }

                let completions = Completion::query()
                    .filter(Completion::user_id.eq(user.id))
                    .get()
                    .await?;
                let freezes = Freeze::query().filter(Freeze::user_id.eq(user.id)).get().await?;

                let mut used_by_month: HashMap<String, i32> = HashMap::new();
                let mut freezes_by_habit: HashMap<u64, Vec<&Freeze>> = HashMap::new();
                for f in &freezes {
                    *used_by_month.entry(f.month_key.clone()).or_insert(0) += 1;
                    freezes_by_habit.entry(f.habit_id).or_default().push(f);
                }

                let mut comps_by_habit: HashMap<u64, Vec<&Completion>> = HashMap::new();
                for c in &completions {
                    comps_by_habit.entry(c.habit_id).or_default().push(c);
                }

                let quota_limit = streak_freeze::quota_for(&tier);

                for habit in &habits {
                    let rule = habit_rule(habit);
                    if rule.schedule == 0 {
                        continue;
                    }

                    let gap_date = schedule::previous_scheduled_date(today, rule.schedule);
                    if gap_date >= today {
                        continue;
                    }

                    let gap_month = streak_freeze::month_key(gap_date);
                    let used = used_by_month.get(&gap_month).copied().unwrap_or(0);
                    let remaining = (quota_limit - used).max(0);
                    if remaining <= 0 {
                        continue;
                    }

                    let h_comps = comps_by_habit.get(&habit.id).map(Vec::as_slice).unwrap_or(&[]);
                    let h_freezes = freezes_by_habit.get(&habit.id).map(Vec::as_slice).unwrap_or(&[]);
                    let idx = build_habit_indexes(habit, h_comps, h_freezes);

                    if idx.counts.get(&gap_date).copied().unwrap_or(0) > 0 || idx.frozen.contains(&gap_date) {
                        continue;
                    }

                    let streak_before_gap = streak::calculate_current_streak(
                        &idx.successful,
                        rule.target_per_week,
                        gap_date,
                        rule.schedule,
                        rule.paused_at,
                    );

                    if !streak_freeze::should_offer_freeze(remaining, streak_before_gap) {
                        continue;
                    }

                    let gap_str = gap_date.to_string();
                    match create!(Freeze {
                        user_id: user.id,
                        habit_id: habit.id,
                        used_at: &gap_str,
                        month_key: &gap_month,
                        reason: Some("auto_freeze".to_owned()),
                    })
                    .await
                    {
                        Ok(_) => {
                            *used_by_month.entry(gap_month.clone()).or_insert(0) += 1;
                            let _ = create!(Event {
                                user_id: user.id,
                                event_type: "auto_freeze_applied",
                                payload: Some(
                                    json!({
                                        "habitId": habit.id,
                                        "date": gap_str,
                                        "monthKey": gap_month,
                                        "streakPreserved": streak_before_gap,
                                    })
                                    .to_string(),
                                ),
                            })
                            .await?;
                        }
                        Err(err) if db::is_unique_violation(&err) => continue,
                        Err(err) => return Err(err),
                    }
                }

                Ok(())
            })
            .await?;
        }

        Ok(())
    }
}
