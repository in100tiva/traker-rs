use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use crate::models::{Habit, User};

#[model]
pub struct Completion {
    pub id: u64,
    pub habit_id: u64,
    pub user_id: u64,
    pub date: String,
    #[default]
    pub count: i32,
    pub note: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub habit: BelongsTo<Habit>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}
