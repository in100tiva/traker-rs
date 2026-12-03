use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("completions", |table| {
            table.id();
            table.foreign_id("habit_id").index().constrained().cascade_on_delete();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table.string("date").length(10);
            table.integer("count").default(1);
            table.text("note").nullable();
            table.timestamps();

            table.unique(["habit_id", "date"]);
            table.index(["user_id", "date"]);
        })
        .await
}
