use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Setting {
    pub id: u64,
    pub user_id: u64,
    pub key: String,
    pub value: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
