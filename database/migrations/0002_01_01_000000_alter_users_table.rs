use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("username").nullable().unique();
            table.string("timezone").default("America/Sao_Paulo");
            table.boolean("is_public_profile").default(false);
        })
        .await
}
