use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("habits", |table| {
            table.id();
            table.foreign_id("user_id").index().constrained().cascade_on_delete();
            table.string("name");
            table.string("slug");
            table.text("description").nullable();
            table.string("emoji").nullable();
            table.string("color").default("#22c55e");
            table.integer("target_per_week").default(7);
            table.integer("target_per_day").nullable();
            table.string("unit").nullable();
            table.boolean("is_negative").default(false);
            table.string("tag").nullable();
            table.integer("schedule").default(127);
            table.integer("sort_order").default(0);
            table.string("trigger_type").nullable();
            table.text("trigger_value").nullable();
            table.boolean("is_public").default(false);
            table.string("paused_at").length(10).nullable();
            table.timestamp("archived_at").nullable();
            table.timestamps();

            table.unique(["user_id", "slug"]);
            table.index(["user_id", "sort_order"]);
        })
        .await
}
