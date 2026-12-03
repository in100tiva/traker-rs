use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct Habit {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub emoji: Option<String>,
    #[default]
    pub color: String,
    #[default]
    pub target_per_week: i32,
    pub target_per_day: Option<i32>,
    pub unit: Option<String>,
    #[default]
    pub is_negative: bool,
    pub tag: Option<String>,
    #[default]
    pub schedule: i32,
    #[default]
    pub sort_order: i32,
    pub trigger_type: Option<String>,
    pub trigger_value: Option<String>,
    #[default]
    pub is_public: bool,
    pub paused_at: Option<String>,
    pub archived_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

pub struct HabitPolicy;

#[policy]
impl HabitPolicy {
    pub fn view(user: &User, habit: &Habit) -> Access {
        Self::owns(user, habit)
    }

    pub fn update(user: &User, habit: &Habit) -> Access {
        Self::owns(user, habit)
    }

    pub fn delete(user: &User, habit: &Habit) -> Access {
        Self::owns(user, habit)
    }
}

impl HabitPolicy {
    fn owns(user: &User, habit: &Habit) -> Access {
        if user.id == habit.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Habit)]
pub struct HabitFactory;

impl HabitFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Habit> {
        let name = fake.words(2);
        let slug = fake.unique().slug();
        create!(Habit {
            user: User::factory(),
            name,
            slug,
        })
    }
}
