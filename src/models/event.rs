use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Event {
    pub id: u64,
    pub user_id: u64,
    #[column("type")]
    pub event_type: String,
    pub payload: Option<String>,
    pub created_at: Timestamp,
}
