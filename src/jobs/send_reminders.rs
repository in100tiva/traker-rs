use std::collections::{HashMap, HashSet};

use laravel::db;
use laravel::http::client;
use laravel::mail::{self, Mailable, Message};
use laravel::model::create;
use laravel::queue::{Queueable, job};
use laravel::time::ToSpan;
use serde_json::json;

use crate::domain::aggregations;
use crate::http::handlers::dto::{habit_rule, load_user_settings_map, user_today};
use crate::jobs::read_automation_settings;
use crate::models::{Completion, Freeze, Habit, ReminderDelivery, User};

#[derive(Clone, Debug)]
pub struct HabitReminderEmail {
    pub user_name: String,
    pub date: String,
    pub pending_habits: Vec<String>,
}

impl Mailable for HabitReminderEmail {
    fn build(&self) -> laravel::Result<Message> {
        let list = self
            .pending_habits
            .iter()
            .map(|name| format!("- {name}"))
            .collect::<Vec<_>>()
            .join("\n");

        let body = format!(
            "Olá, {}!\n\nVocê ainda tem {} hábito(s) pendente(s) hoje ({}):\n{}\n\nRegistre seu progresso no Traker para manter sua sequência.",
            self.user_name,
            self.pending_habits.len(),
            self.date,
            list,
        );

        Ok(Message::new()
            .subject(format!("Lembrete de hábitos — {}", self.date))
            .text(body))
    }
}

#[derive(Queueable)]
pub struct SendReminders;

#[job]
impl SendReminders {
    async fn handle(self) -> laravel::Result<()> {
        let users = User::all().await?;

        for user in users {
            let settings = load_user_settings_map(user.id).await?;
            let auto = read_automation_settings(&settings);
            if !auto.email_reminders_enabled && auto.webhook_url.is_none() {
                continue;
            }

            let today = user_today(&user);
            let today_str = today.to_string();

            let habits = Habit::query()
                .filter(Habit::user_id.eq(user.id))
                .filter(Habit::archived_at.is_null())
                .order_by(Habit::sort_order.asc())
                .order_by(Habit::id.asc())
                .get()
                .await?;

            if habits.is_empty() {
                continue;
            }

            let completions = Completion::query()
                .filter(Completion::user_id.eq(user.id))
                .filter(Completion::date.eq(&today_str))
                .get()
                .await?;
            let freezes = Freeze::query()
                .filter(Freeze::user_id.eq(user.id))
                .filter(Freeze::used_at.eq(&today_str))
                .get()
                .await?;

            let counts_today: HashMap<u64, i32> = completions.into_iter().map(|c| (c.habit_id, c.count)).collect();
            let frozen_today: HashSet<u64> = freezes.into_iter().map(|f| f.habit_id).collect();

            let pending_names: Vec<String> = habits
                .iter()
                .filter(|h| {
                    let rule = habit_rule(h);
                    let count = counts_today.get(&h.id).copied().unwrap_or(0);
                    let frozen = frozen_today.contains(&h.id);
                    aggregations::is_pending_today(&rule, false, count, frozen, today)
                })
                .map(|h| h.name.clone())
                .collect();

            if pending_names.is_empty() {
                continue;
            }

            if let Some(webhook_url) = auto.webhook_url
                && claim_delivery(user.id, "webhook", &today_str).await?
            {
                let summary = format!(
                    "Você tem {} hábito(s) pendente(s) hoje ({}): {}",
                    pending_names.len(),
                    today_str,
                    pending_names.join(", ")
                );
                client::post(&webhook_url)
                    .timeout(5.seconds())
                    .json(json!({
                        "title": "Lembrete de Hábitos — Traker",
                        "message": summary,
                        "date": today_str,
                        "pendingCount": pending_names.len(),
                        "pendingHabits": pending_names,
                    }))
                    .ensure_successful()
                    .await?;
            }

            if auto.email_reminders_enabled && claim_delivery(user.id, "email", &today_str).await? {
                mail::to(&user.email)
                    .send(HabitReminderEmail {
                        user_name: user.name.clone(),
                        date: today_str.clone(),
                        pending_habits: pending_names.clone(),
                    })
                    .await?;
            }
        }

        Ok(())
    }
}

async fn claim_delivery(user_id: u64, kind: &str, sent_for_date: &str) -> laravel::Result<bool> {
    let exists = ReminderDelivery::query()
        .filter(ReminderDelivery::user_id.eq(user_id))
        .filter(ReminderDelivery::kind.eq(kind))
        .filter(ReminderDelivery::sent_for_date.eq(sent_for_date))
        .exists()
        .await?;
    if exists {
        return Ok(false);
    }

    match create!(ReminderDelivery {
        user_id,
        habit_id: None::<u64>,
        kind,
        sent_for_date,
    })
    .await
    {
        Ok(_) => Ok(true),
        Err(err) if db::is_unique_violation(&err) => Ok(false),
        Err(err) => Err(err),
    }
}
