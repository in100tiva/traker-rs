use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("xp_log", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table
                .foreign_id("habit_id")
                .nullable()
                .index()
                .constrained()
                .null_on_delete();
            table.integer("amount");
            table.string("kind");
            table.text("payload").nullable();
            table.timestamp("created_at").use_current();

            table.index(["user_id", "created_at"]);
        })
        .await
}
