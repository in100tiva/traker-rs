use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("reminder_deliveries", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table
                .foreign_id("habit_id")
                .nullable()
                .index()
                .constrained()
                .null_on_delete();
            table.string("kind");
            table.string("sent_for_date").length(10);
            table.timestamp("created_at").use_current();

            table.unique(["user_id", "kind", "sent_for_date"]);
        })
        .await
}
