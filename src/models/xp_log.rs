use laravel::model::model;
use laravel::time::Timestamp;

#[model(table = "xp_log")]
pub struct XpLog {
    pub id: u64,
    pub user_id: u64,
    pub habit_id: Option<u64>,
    pub amount: i32,
    pub kind: String,
    pub payload: Option<String>,
    pub created_at: Timestamp,
}
