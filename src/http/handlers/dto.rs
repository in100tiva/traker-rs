use std::collections::{BTreeSet, HashMap};

use laravel::time::civil::Date;
use laravel::time::{Timestamp, tz::TimeZone};
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::Value;

#[laravel::query]
pub struct DateQuery {
    pub date: Option<String>,
}

use crate::domain::aggregations::{self, HeatmapCell, StreakHistoryPoint, WeekdayPoint, WeeklyBucket};
use crate::domain::gamification::{self, LevelInfo};
use crate::domain::schedule::parse_schedule;
use crate::domain::streak::{self, HabitRule};
use crate::domain::streak_freeze;
use crate::models::{Completion, Event, Freeze, Habit, Setting, User, XpLog};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub username: Option<String>,
    pub timezone: String,
    pub is_public_profile: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl From<&User> for UserDto {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            name: user.name.clone(),
            email: user.email.clone(),
            username: user.username.clone(),
            timezone: user.timezone.clone(),
            is_public_profile: user.is_public_profile,
            created_at: user.created_at,
            updated_at: user.updated_at,
        }
    }
}

impl From<User> for UserDto {
    fn from(user: User) -> Self {
        Self::from(&user)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitDto {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub emoji: Option<String>,
    pub color: String,
    pub target_per_week: i32,
    pub target_per_day: Option<i32>,
    pub unit: Option<String>,
    pub is_negative: bool,
    pub tag: Option<String>,
    pub schedule: i32,
    pub sort_order: i32,
    pub trigger_type: Option<String>,
    pub trigger_value: Option<String>,
    pub is_public: bool,
    pub paused_at: Option<String>,
    pub archived_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl From<&Habit> for HabitDto {
    fn from(habit: &Habit) -> Self {
        Self {
            id: habit.id,
            user_id: habit.user_id,
            name: habit.name.clone(),
            slug: habit.slug.clone(),
            description: habit.description.clone(),
            emoji: habit.emoji.clone(),
            color: habit.color.clone(),
            target_per_week: habit.target_per_week,
            target_per_day: habit.target_per_day,
            unit: habit.unit.clone(),
            is_negative: habit.is_negative,
            tag: habit.tag.clone(),
            schedule: habit.schedule,
            sort_order: habit.sort_order,
            trigger_type: habit.trigger_type.clone(),
            trigger_value: habit.trigger_value.clone(),
            is_public: habit.is_public,
            paused_at: habit.paused_at.clone(),
            archived_at: habit.archived_at,
            created_at: habit.created_at,
            updated_at: habit.updated_at,
        }
    }
}

impl From<Habit> for HabitDto {
    fn from(habit: Habit) -> Self {
        Self::from(&habit)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitWithStatsDto {
    #[serde(flatten)]
    pub habit: HabitDto,
    pub current_streak: i32,
    pub longest_streak: i32,
    pub weekly_goal_streak: i32,
    pub weekly_count: i32,
    pub completion_rate_30d: f64,
    pub total_completions: usize,
    pub last_completion_date: Option<Date>,
    pub today_count: i32,
    pub today_note: Option<String>,
    pub is_completed_today: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletionDto {
    pub id: u64,
    pub habit_id: u64,
    pub user_id: u64,
    pub date: String,
    pub count: i32,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl From<&Completion> for CompletionDto {
    fn from(c: &Completion) -> Self {
        Self {
            id: c.id,
            habit_id: c.habit_id,
            user_id: c.user_id,
            date: c.date.clone(),
            count: c.count,
            note: c.note.clone(),
            created_at: c.created_at,
            updated_at: c.updated_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FreezeDto {
    pub id: u64,
    pub user_id: u64,
    pub habit_id: u64,
    pub used_at: String,
    pub month_key: String,
    pub reason: Option<String>,
    pub created_at: Timestamp,
}

impl From<&Freeze> for FreezeDto {
    fn from(f: &Freeze) -> Self {
        Self {
            id: f.id,
            user_id: f.user_id,
            habit_id: f.habit_id,
            used_at: f.used_at.clone(),
            month_key: f.month_key.clone(),
            reason: f.reason.clone(),
            created_at: f.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct XpLogDto {
    pub id: u64,
    pub user_id: u64,
    pub habit_id: Option<u64>,
    pub amount: i32,
    pub kind: String,
    pub payload: Value,
    pub created_at: Timestamp,
}

impl From<&XpLog> for XpLogDto {
    fn from(x: &XpLog) -> Self {
        Self {
            id: x.id,
            user_id: x.user_id,
            habit_id: x.habit_id,
            amount: x.amount,
            kind: x.kind.clone(),
            payload: parse_json_payload(x.payload.as_deref()),
            created_at: x.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventDto {
    pub id: u64,
    pub user_id: u64,
    #[serde(rename = "type")]
    pub event_type: String,
    pub payload: Value,
    pub created_at: Timestamp,
}

impl From<&Event> for EventDto {
    fn from(e: &Event) -> Self {
        Self {
            id: e.id,
            user_id: e.user_id,
            event_type: e.event_type.clone(),
            payload: parse_json_payload(e.payload.as_deref()),
            created_at: e.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitInsightsDto {
    pub habit: HabitDto,
    pub current_streak: i32,
    pub longest_streak: i32,
    pub weekly_goal_streak: i32,
    pub completion_rate: f64,
    pub total_completions: usize,
    pub last_completion: Option<Date>,
    pub weekly_counts: Vec<WeeklyBucket>,
    pub weekday_histogram: Vec<WeekdayPoint>,
    pub streak_history: Vec<StreakHistoryPoint>,
    pub heatmap: Vec<HeatmapCell>,
    pub freezes: Vec<FreezeDto>,
}

pub struct HabitIndexes {
    pub rule: HabitRule,
    pub counts: HashMap<Date, i32>,
    pub notes: HashMap<Date, String>,
    pub frozen: BTreeSet<Date>,
    pub successful: BTreeSet<Date>,
}

pub fn parse_json_payload(raw: Option<&str>) -> Value {
    match raw {
        None => Value::Null,
        Some(text) => serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned())),
    }
}

pub fn encode_optional_json_value(value: Option<Value>) -> Option<String> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty() { None } else { Some(text) }
        }
        Some(other) => serde_json::to_string(&other).ok(),
    }
}

pub fn validate_timezone_str(tz: &str) -> laravel::Result<()> {
    if TimeZone::get(tz).is_err() {
        invalid!(timezone => "Fuso horário IANA inválido.");
    }
    Ok(())
}

pub fn user_today(user: &User) -> Date {
    let tz = if user.timezone.trim().is_empty() {
        "UTC"
    } else {
        user.timezone.as_str()
    };
    laravel::now().in_tz(tz).unwrap_or_else(|_| laravel::now()).date()
}

pub fn parse_date_field(raw: &str, field: &str) -> laravel::Result<Date> {
    match raw.trim().parse::<Date>() {
        Ok(date) => Ok(date),
        Err(_) => invalid!(field.to_string() => "Data inválida; use o formato YYYY-MM-DD."),
    }
}

pub fn parse_date_or_today(raw: Option<&str>, user: &User) -> laravel::Result<Date> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(text) => parse_date_field(text, "date"),
        None => Ok(user_today(user)),
    }
}

pub fn habit_rule(habit: &Habit) -> HabitRule {
    HabitRule {
        target_per_week: habit.target_per_week,
        target_per_day: habit.target_per_day.unwrap_or(1).max(1),
        schedule: parse_schedule(habit.schedule),
        is_negative: habit.is_negative,
        paused_at: habit.paused_at.as_deref().and_then(|s| s.parse::<Date>().ok()),
    }
}

pub fn build_habit_indexes(habit: &Habit, completions: &[&Completion], freezes: &[&Freeze]) -> HabitIndexes {
    let rule = habit_rule(habit);
    let mut counts = HashMap::with_capacity(completions.len());
    let mut notes = HashMap::new();

    for c in completions {
        if let Ok(date) = c.date.parse::<Date>() {
            counts.insert(date, c.count);
            if let Some(note) = c.note.as_ref().filter(|n| !n.trim().is_empty()) {
                notes.insert(date, note.clone());
            }
        }
    }

    let mut frozen = BTreeSet::new();
    for f in freezes {
        if let Ok(date) = f.used_at.parse::<Date>() {
            frozen.insert(date);
        }
    }

    let successful = streak::successful_dates(&counts, &frozen, &rule);

    HabitIndexes {
        rule,
        counts,
        notes,
        frozen,
        successful,
    }
}

pub fn compute_habit_stats(
    habit: &Habit,
    completions: &[&Completion],
    freezes: &[&Freeze],
    today: Date,
) -> (HabitWithStatsDto, HabitIndexes) {
    let idx = build_habit_indexes(habit, completions, freezes);

    let current_streak = streak::calculate_current_streak(
        &idx.successful,
        idx.rule.target_per_week,
        today,
        idx.rule.schedule,
        idx.rule.paused_at,
    );
    let longest_streak = streak::calculate_longest_streak(&idx.successful, idx.rule.target_per_week, idx.rule.schedule);
    let weekly_goal_streak = streak::calculate_weekly_goal_streak(&idx.successful, idx.rule.target_per_week, today);
    let weekly_count = aggregations::weekly_count(&idx.successful, today);
    let completion_rate_30d =
        aggregations::completion_rate(&idx.successful, idx.rule.schedule, idx.rule.paused_at, today, 30);
    let total_completions = idx.counts.values().filter(|&&c| c > 0).count();
    let last_completion_date = idx.counts.iter().filter(|&(_, &c)| c > 0).map(|(d, _)| *d).max();
    let today_count = idx.counts.get(&today).copied().unwrap_or(0);
    let today_note = idx.notes.get(&today).cloned();

    let dto = HabitWithStatsDto {
        habit: HabitDto::from(habit),
        current_streak,
        longest_streak,
        weekly_goal_streak,
        weekly_count,
        completion_rate_30d,
        total_completions,
        last_completion_date,
        today_count,
        today_note,
        is_completed_today: today_count > 0,
    };

    (dto, idx)
}

pub fn build_habit_insights(
    habit: &Habit,
    completions: &[&Completion],
    freezes: &[&Freeze],
    today: Date,
) -> HabitInsightsDto {
    let (stats, idx) = compute_habit_stats(habit, completions, freezes, today);

    let positive_dates: Vec<Date> = idx.counts.iter().filter(|&(_, &c)| c > 0).map(|(d, _)| *d).collect();

    HabitInsightsDto {
        habit: stats.habit,
        current_streak: stats.current_streak,
        longest_streak: stats.longest_streak,
        weekly_goal_streak: stats.weekly_goal_streak,
        completion_rate: stats.completion_rate_30d,
        total_completions: stats.total_completions,
        last_completion: stats.last_completion_date,
        weekly_counts: aggregations::weekly_buckets(&idx.successful, 12),
        weekday_histogram: aggregations::weekday_histogram(&positive_dates, today),
        streak_history: aggregations::streak_history(&idx.successful, idx.rule.schedule, today, 90),
        heatmap: aggregations::build_heatmap_12_months(&idx.counts, today),
        freezes: freezes.iter().copied().map(FreezeDto::from).collect(),
    }
}

pub async fn unique_habit_slug(user_id: u64, name: &str, ignore_habit_id: Option<u64>) -> laravel::Result<String> {
    let base = streak::slugify_habit_name(name);
    let existing: BTreeSet<String> = Habit::query()
        .filter(Habit::user_id.eq(user_id))
        .get()
        .await?
        .into_iter()
        .filter(|h| Some(h.id) != ignore_habit_id)
        .map(|h| h.slug)
        .collect();

    if !existing.contains(&base) {
        return Ok(base);
    }

    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if !existing.contains(&candidate) {
            return Ok(candidate);
        }
        suffix += 1;
    }
}

pub async fn load_user_settings_map(user_id: u64) -> laravel::Result<HashMap<String, String>> {
    let rows = Setting::query().filter(Setting::user_id.eq(user_id)).get().await?;
    Ok(rows.into_iter().map(|s| (s.key, s.value)).collect())
}

pub fn tier_from_settings(settings: &HashMap<String, String>) -> &str {
    settings
        .get("plan_tier")
        .or_else(|| settings.get("planTier"))
        .map(|raw| {
            let trimmed = raw.trim().trim_matches('"');
            if trimmed.eq_ignore_ascii_case("premium") {
                "premium"
            } else {
                "free"
            }
        })
        .unwrap_or("free")
}

pub struct GamificationSnapshot {
    pub xp_total: i64,
    pub level_info: LevelInfo,
    pub recent_xp: Vec<XpLogDto>,
    pub freezes: Vec<FreezeDto>,
    pub freezes_used_this_month: i32,
    pub freeze_quota: i32,
}

pub async fn load_gamification_snapshot(
    user_id: u64,
    today: Date,
    settings: &HashMap<String, String>,
    freezes_opt: Option<&[Freeze]>,
) -> laravel::Result<GamificationSnapshot> {
    let xp_logs = XpLog::query()
        .filter(XpLog::user_id.eq(user_id))
        .order_by(XpLog::id.desc())
        .get()
        .await?;

    let xp_total: i64 = xp_logs.iter().map(|x| i64::from(x.amount)).sum();
    let recent_xp: Vec<XpLogDto> = xp_logs.iter().take(50).map(XpLogDto::from).collect();

    let owned_freezes;
    let freezes: &[Freeze] = match freezes_opt {
        Some(slice) => slice,
        None => {
            owned_freezes = Freeze::query()
                .filter(Freeze::user_id.eq(user_id))
                .order_by(Freeze::used_at.desc())
                .order_by(Freeze::id.desc())
                .get()
                .await?;
            &owned_freezes
        }
    };

    let month = streak_freeze::month_key(today);
    let used_this_month = freezes.iter().filter(|f| f.month_key == month).count() as i32;
    let quota = streak_freeze::quota_summary(tier_from_settings(settings), month, used_this_month);

    Ok(GamificationSnapshot {
        xp_total,
        level_info: gamification::level_from_xp(xp_total),
        recent_xp,
        freezes: freezes.iter().map(FreezeDto::from).collect(),
        freezes_used_this_month: quota.used,
        freeze_quota: quota.total,
    })
}
