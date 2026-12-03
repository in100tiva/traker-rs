use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Freeze {
    pub id: u64,
    pub user_id: u64,
    pub habit_id: u64,
    pub used_at: String,
    pub month_key: String,
    pub reason: Option<String>,
    pub created_at: Timestamp,
}
