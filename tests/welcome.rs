use laravel::testing::prelude::*;

#[laravel::test]
async fn the_spa_root_renders(app: Application) {
    app.get("/").await.assert_ok();
}
