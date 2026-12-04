use laravel::schedule::{self, Schedule};

use crate::jobs::{ApplyAutoFreezes, SendReminders};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.job(ApplyAutoFreezes).hourly();
    schedule.job(SendReminders).every_fifteen_minutes();
}
