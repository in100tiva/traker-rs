use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("events", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table.string("type");
            table.text("payload").nullable();
            table.timestamp("created_at").use_current();

            table.index(["user_id", "type", "created_at"]);
        })
        .await
}
