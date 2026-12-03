use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct ReminderDelivery {
    pub id: u64,
    pub user_id: u64,
    pub habit_id: Option<u64>,
    pub kind: String,
    pub sent_for_date: String,
    pub created_at: Timestamp,
}
