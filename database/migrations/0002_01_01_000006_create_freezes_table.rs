use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("freezes", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table.foreign_id("habit_id").index().constrained().cascade_on_delete();
            table.string("used_at").length(10);
            table.string("month_key").length(7);
            table.string("reason").nullable();
            table.timestamp("created_at").use_current();

            table.unique(["habit_id", "used_at"]);
            table.index(["user_id", "month_key"]);
        })
        .await
}
