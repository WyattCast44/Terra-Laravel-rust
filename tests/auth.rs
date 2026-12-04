use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn demo_user() -> User {
    create!(User {
        name: "Terra Demo",
        email: "demo@terra.test",
        password: "terra-demo-pass",
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn the_health_route_responds(app: Application) {
    app.get("/up").await.assert_ok();
}

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get("/map").await.assert_redirect_to("/login");
    app.get("/").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_sign_in_form_renders(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("Sign in")
        .assert_see(&format!(
            "<meta name=\"terra-revision\" content=\"{}\">",
            app::revision::REVISION
        ))
        .assert_see(&format!("Revision {}", app::revision::REVISION));
}

#[laravel::test]
async fn a_demo_user_can_sign_in_and_open_the_map(app: Application) {
    demo_user().await;

    app.post("/login")
        .form([
            ("email", "Demo@Terra.test"),
            ("password", "terra-demo-pass"),
        ])
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("id=\"map\"")
        .assert_see("demo@terra.test");
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) {
    demo_user().await;

    app.post("/login")
        .from("/login")
        .form([
            ("email", "demo@terra.test"),
            ("password", "not-the-password"),
        ])
        .follow_redirects()
        .await
        .assert_see("These credentials do not match our records.");

    app.get("/map").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn the_map_page_carries_the_online_source(app: Application) {
    let user = demo_user().await;

    app.get("/map")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_see("data-online-tiles=\"https://tile.openstreetmap.org/{z}/{x}/{y}.png\"");
}

#[laravel::test]
async fn signing_out_closes_the_map(app: Application) {
    let user = demo_user().await;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login");
}
