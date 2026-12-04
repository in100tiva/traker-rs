use app::jobs::{ApplyAutoFreezes, HabitReminderEmail, SendReminders};
use app::models::{Completion, Event, Freeze, Habit, ReminderDelivery, Setting, User};
use laravel::http::client;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn apply_auto_freezes_protects_eligible_gap_once_idempotently(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let alice = create!(User {
        name: "Alice Auto",
        email: "alice-auto@example.com",
        timezone: "UTC",
        password: "secret-password-123",
    })
    .await?;

    create!(Setting {
        user_id: alice.id,
        key: "app",
        value: json!({ "autoFreezeEnabled": true }).to_string(),
    })
    .await?;

    let habit = create!(Habit {
        user_id: alice.id,
        name: "Meditar",
        slug: "meditar",
        color: "#c8523b",
        target_per_week: 7,
        schedule: 127,
        sort_order: 0,
    })
    .await?;

    // Sequência de 3 dias antes da lacuna de 2026-11-09
    for day in ["2026-11-06", "2026-11-07", "2026-11-08"] {
        create!(Completion {
            habit_id: habit.id,
            user_id: alice.id,
            date: day,
            count: 1,
            note: None::<String>,
        })
        .await?;
    }

    // 1ª execução aplica freeze em 2026-11-09
    app.job(ApplyAutoFreezes).await.assert_succeeded();

    let freezes_after_first = Freeze::query().filter(Freeze::user_id.eq(alice.id)).count().await?;
    let events_after_first = Event::query()
        .filter(Event::user_id.eq(alice.id))
        .filter(Event::event_type.eq("auto_freeze_applied"))
        .count()
        .await?;
    assert_eq!(freezes_after_first, 1);
    assert_eq!(events_after_first, 1);

    let applied = Freeze::query()
        .filter(Freeze::habit_id.eq(habit.id))
        .first()
        .await?
        .expect("freeze criado");
    assert_eq!(applied.used_at, "2026-11-09");
    assert_eq!(applied.reason.as_deref(), Some("auto_freeze"));

    // 2ª execução no mesmo dia é idempotente (sem duplicata)
    app.job(ApplyAutoFreezes).await.assert_succeeded();

    let freezes_after_second = Freeze::query().filter(Freeze::user_id.eq(alice.id)).count().await?;
    let events_after_second = Event::query()
        .filter(Event::user_id.eq(alice.id))
        .filter(Event::event_type.eq("auto_freeze_applied"))
        .count()
        .await?;
    assert_eq!(freezes_after_second, 1);
    assert_eq!(events_after_second, 1);

    Ok(())
}

#[laravel::test]
async fn send_reminders_dispatches_webhook_and_email_once_per_day(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-11-10T15:00:00Z".parse::<Timestamp>()?);

    let alice = create!(User {
        name: "Alice Lembrar",
        email: "alice-rem@example.com",
        timezone: "UTC",
        password: "secret-password-123",
    })
    .await?;

    create!(Setting {
        user_id: alice.id,
        key: "app",
        value: json!({
            "emailRemindersEnabled": true,
            "webhookUrl": "https://ntfy.example.com/traker-test"
        })
        .to_string(),
    })
    .await?;

    create!(Habit {
        user_id: alice.id,
        name: "Ler 10 páginas",
        slug: "ler-10-paginas",
        color: "#22c55e",
        target_per_week: 7,
        schedule: 127,
        sort_order: 0,
    })
    .await?;

    // Usuário sem pendências hoje não recebe lembrete
    let bob = create!(User {
        name: "Bob Concluído",
        email: "bob-done@example.com",
        timezone: "UTC",
        password: "secret-password-123",
    })
    .await?;
    create!(Setting {
        user_id: bob.id,
        key: "app",
        value: json!({ "emailRemindersEnabled": true }).to_string(),
    })
    .await?;
    let bob_habit = create!(Habit {
        user_id: bob.id,
        name: "Caminhar",
        slug: "caminhar",
        color: "#22c55e",
        target_per_week: 7,
        schedule: 127,
        sort_order: 0,
    })
    .await?;
    create!(Completion {
        habit_id: bob_habit.id,
        user_id: bob.id,
        date: "2026-11-10",
        count: 1,
        note: None::<String>,
    })
    .await?;

    let http = client::fake();
    let mail = mail::fake();

    // 1ª execução envia 1 webhook e 1 email apenas para Alice
    app.job(SendReminders).await.assert_succeeded();

    http.assert_sent_count(1);
    mail.assert_sent_times::<HabitReminderEmail>(1);
    mail.assert_sent_where::<HabitReminderEmail>(|sent| {
        sent.has_to("alice-rem@example.com") && sent.mailable().pending_habits == vec!["Ler 10 páginas".to_owned()]
    });

    assert_eq!(
        ReminderDelivery::query()
            .filter(ReminderDelivery::user_id.eq(alice.id))
            .count()
            .await?,
        2
    );

    // 2ª execução no mesmo dia faz no-op idempotente
    app.job(SendReminders).await.assert_succeeded();

    http.assert_sent_count(1);
    mail.assert_sent_times::<HabitReminderEmail>(1);

    Ok(())
}
