use std::collections::{BTreeSet, HashMap};

use laravel::auth::Authenticated;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use crate::domain::aggregations;
use crate::domain::schedule::ALL_DAYS_SCHEDULE;
use crate::http::handlers::dto::{
    CompletionDto, DateQuery, EventDto, HabitDto, HabitWithStatsDto, compute_habit_stats, load_gamification_snapshot,
    load_user_settings_map, parse_date_or_today, unique_habit_slug, user_today,
};
use crate::models::{Completion, Event, Freeze, Habit, User};

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<DateQuery>,
) -> laravel::Result<Json<Value>> {
    let today = parse_date_or_today(query.date.as_deref(), &user)?;
    let cutoff = today.minus(366.days()).to_string();
    let today_str = today.to_string();

    let habits = Habit::query()
        .filter(Habit::user_id.eq(user.id))
        .order_by(Habit::sort_order.asc())
        .order_by(Habit::id.asc())
        .get()
        .await?;

    let all_completions = Completion::query()
        .filter(Completion::user_id.eq(user.id))
        .order_by(Completion::date.asc())
        .order_by(Completion::id.asc())
        .get()
        .await?;

    let freezes = Freeze::query()
        .filter(Freeze::user_id.eq(user.id))
        .order_by(Freeze::used_at.desc())
        .order_by(Freeze::id.desc())
        .get()
        .await?;

    let settings = load_user_settings_map(user.id).await?;
    let gamification = load_gamification_snapshot(user.id, today, &settings, Some(&freezes)).await?;

    let recent_events_rows = Event::query()
        .filter(Event::user_id.eq(user.id))
        .order_by(Event::id.desc())
        .limit(200)
        .get()
        .await?;

    let mut comps_by_habit: HashMap<u64, Vec<&Completion>> = HashMap::new();
    for c in &all_completions {
        comps_by_habit.entry(c.habit_id).or_default().push(c);
    }

    let mut freezes_by_habit: HashMap<u64, Vec<&Freeze>> = HashMap::new();
    for f in &freezes {
        freezes_by_habit.entry(f.habit_id).or_default().push(f);
    }

    let mut habit_dtos = Vec::with_capacity(habits.len());
    let mut habit_indexes = Vec::with_capacity(habits.len());
    let mut global_counts: HashMap<Date, i32> = HashMap::new();
    let mut all_positive_dates: Vec<Date> = Vec::new();
    let mut union_successful: BTreeSet<Date> = BTreeSet::new();

    for habit in &habits {
        let h_comps = comps_by_habit.get(&habit.id).map(Vec::as_slice).unwrap_or(&[]);
        let h_freezes = freezes_by_habit.get(&habit.id).map(Vec::as_slice).unwrap_or(&[]);

        let (stats, idx) = compute_habit_stats(habit, h_comps, h_freezes, today);

        if habit.archived_at.is_none() {
            for (&d, &count) in &idx.counts {
                if count > 0 {
                    *global_counts.entry(d).or_insert(0) += 1;
                    all_positive_dates.push(d);
                }
            }
            for &d in &idx.successful {
                union_successful.insert(d);
            }
        }

        habit_dtos.push(stats);
        habit_indexes.push((habit.id, habit.archived_at.is_some(), idx));
    }

    let pending_items: Vec<_> = habit_indexes
        .iter()
        .map(|(habit_id, is_archived, idx)| {
            let today_count = idx.counts.get(&today).copied().unwrap_or(0);
            let frozen_today = idx.frozen.contains(&today);
            (*habit_id, &idx.rule, *is_archived, today_count, frozen_today)
        })
        .collect();
    let pending_today = aggregations::pending_today_summary(&pending_items, today);

    let recent_completions: Vec<CompletionDto> = all_completions
        .iter()
        .filter(|c| c.date >= cutoff && c.date <= today_str)
        .map(CompletionDto::from)
        .collect();

    let heatmap = aggregations::build_heatmap_12_months(&global_counts, today);
    let weekday_histogram = aggregations::weekday_histogram(&all_positive_dates, today);
    let streak_trend = aggregations::streak_history(&union_successful, ALL_DAYS_SCHEDULE, today, 90);
    let recent_events: Vec<EventDto> = recent_events_rows.iter().map(EventDto::from).collect();

    let habits_payload: Vec<HabitWithStatsDto> = habit_dtos;

    Ok(Json(json!({
        "habits": habits_payload,
        "completions": recent_completions,
        "pendingToday": pending_today,
        "heatmap": heatmap,
        "weekdayHistogram": weekday_histogram,
        "streakTrend": streak_trend,
        "xpTotal": gamification.xp_total,
        "levelInfo": gamification.level_info,
        "recentXp": gamification.recent_xp,
        "freezes": gamification.freezes,
        "freezesUsedThisMonth": gamification.freezes_used_this_month,
        "freezeQuota": gamification.freeze_quota,
        "recentEvents": recent_events,
        "settings": settings,
    })))
}

struct DemoHabitSpec {
    name: &'static str,
    description: &'static str,
    emoji: &'static str,
    color: &'static str,
    target_per_week: i32,
    target_per_day: Option<i32>,
    unit: Option<&'static str>,
    is_negative: bool,
    tag: &'static str,
    trigger_type: &'static str,
    trigger_value: &'static str,
    days_ago: &'static [i64],
}

const DEMO_HABITS: &[DemoHabitSpec] = &[
    DemoHabitSpec {
        name: "Beber água ao acordar",
        description: "Hidratação logo nos primeiros 15 minutos do dia",
        emoji: "💧",
        color: "#0ea5e9",
        target_per_week: 7,
        target_per_day: Some(8),
        unit: Some("copos"),
        is_negative: false,
        tag: "saude",
        trigger_type: "after_habit",
        trigger_value: "Ao levantar da cama",
        days_ago: &[1, 2, 3, 4],
    },
    DemoHabitSpec {
        name: "Leitura focada",
        description: "Pelo menos 15 páginas antes de checar mensagens",
        emoji: "📖",
        color: "#c8523b",
        target_per_week: 5,
        target_per_day: None,
        unit: None,
        is_negative: false,
        tag: "mente",
        trigger_type: "time",
        trigger_value: "07:30",
        days_ago: &[1, 2, 4],
    },
    DemoHabitSpec {
        name: "Movimento diário",
        description: "Caminhada, corrida ou treino curto de 25 min",
        emoji: "🏃",
        color: "#22c55e",
        target_per_week: 4,
        target_per_day: None,
        unit: None,
        is_negative: false,
        tag: "energia",
        trigger_type: "time",
        trigger_value: "18:00",
        days_ago: &[1, 3],
    },
    DemoHabitSpec {
        name: "Sem telas após 22h",
        description: "Evitar celular na cama para dormir melhor",
        emoji: "🌙",
        color: "#8b5cf6",
        target_per_week: 7,
        target_per_day: None,
        unit: None,
        is_negative: true,
        tag: "sono",
        trigger_type: "location",
        trigger_value: "Quarto",
        days_ago: &[1, 2],
    },
];

pub async fn bootstrap_demo(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    let has_habits = Habit::query().filter(Habit::user_id.eq(user.id)).exists().await?;

    if has_habits {
        return Ok(Json(json!({
            "created": 0,
            "habits": [],
        })));
    }

    let today = user_today(&user);

    let created_habits = db::transaction(async |_| {
        let mut created = Vec::with_capacity(DEMO_HABITS.len());

        for (idx, spec) in DEMO_HABITS.iter().enumerate() {
            let slug = unique_habit_slug(user.id, spec.name, None).await?;
            let habit = create!(Habit {
                user_id: user.id,
                name: spec.name,
                slug,
                description: Some(spec.description.to_owned()),
                emoji: Some(spec.emoji.to_owned()),
                color: spec.color,
                target_per_week: spec.target_per_week,
                target_per_day: spec.target_per_day,
                unit: spec.unit.map(str::to_owned),
                is_negative: spec.is_negative,
                tag: Some(spec.tag.to_owned()),
                schedule: ALL_DAYS_SCHEDULE,
                sort_order: idx as i32,
                trigger_type: Some(spec.trigger_type.to_owned()),
                trigger_value: Some(spec.trigger_value.to_owned()),
                is_public: false,
                paused_at: None::<String>,
                archived_at: None::<Timestamp>,
            })
            .await?;

            for &ago in spec.days_ago {
                let d = today.minus(ago.days()).to_string();
                let count = spec.target_per_day.unwrap_or(1);
                let _ = create!(Completion {
                    habit_id: habit.id,
                    user_id: user.id,
                    date: d,
                    count,
                    note: None::<String>,
                })
                .await?;
            }

            created.push(HabitDto::from(habit));
        }

        let _ = create!(Event {
            user_id: user.id,
            event_type: "demo_bootstrapped",
            payload: Some(json!({ "count": created.len() }).to_string()),
        })
        .await?;

        Ok(created)
    })
    .await?;

    Ok(Json(json!({
        "created": created_habits.len(),
        "habits": created_habits,
    })))
}
