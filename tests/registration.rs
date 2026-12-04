use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

fn registration_closed() -> Application {
    app::testing::configure()
        .with_env("REGISTRATION_ENABLED", "false")
        .create()
}

fn sign_up(
    name: &str,
    email: &str,
    password: &str,
    confirmation: &str,
) -> [(&'static str, String); 4] {
    [
        ("name", name.to_owned()),
        ("email", email.to_owned()),
        ("password", password.to_owned()),
        ("password_confirmation", confirmation.to_owned()),
    ]
}

#[laravel::test]
async fn the_sign_in_page_links_to_registration(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("href=\"/register\"");
    app.get("/register")
        .await
        .assert_ok()
        .assert_see("Create account");
}

#[laravel::test]
async fn a_new_user_can_register_and_open_the_map(app: Application) -> laravel::Result<()> {
    app.post("/register")
        .from("/register")
        .form(sign_up(
            "Ada Lovelace",
            "Ada@Example.com",
            "analytical-engine",
            "analytical-engine",
        ))
        .follow_redirects()
        .await
        .assert_ok()
        .assert_see("id=\"map\"")
        .assert_see("ada@example.com");

    let user = User::first_where(User::email.eq("ada@example.com"))
        .await?
        .unwrap();
    assert_eq!(user.name, "Ada Lovelace");
    assert_eq!(user.map_source, "online");

    Ok(())
}

#[laravel::test]
async fn the_new_account_can_sign_in_later(app: Application) {
    app.post("/register")
        .form(sign_up(
            "Ada",
            "ada@example.com",
            "analytical-engine",
            "analytical-engine",
        ))
        .await;
    app.post("/logout").await;

    app.post("/login")
        .form([
            ("email", "ada@example.com"),
            ("password", "analytical-engine"),
        ])
        .follow_redirects()
        .await
        .assert_see("id=\"map\"");
}

#[laravel::test]
async fn an_email_can_only_register_once(app: Application) -> laravel::Result<()> {
    create!(User {
        name: "Ada",
        email: "ada@example.com",
        password: "analytical-engine"
    })
    .await?;

    app.post("/register")
        .from("/register")
        .form(sign_up(
            "Imposter",
            "ADA@example.com",
            "something-else",
            "something-else",
        ))
        .follow_redirects()
        .await
        .assert_see("Create account")
        .assert_see("field-error");

    assert_eq!(
        User::query()
            .filter(User::email.eq("ada@example.com"))
            .get()
            .await?
            .len(),
        1
    );

    Ok(())
}

#[laravel::test]
async fn passwords_must_be_long_enough_and_confirmed(app: Application) -> laravel::Result<()> {
    for (password, confirmation) in [
        ("short", "short"),
        ("analytical-engine", "difference-engine"),
    ] {
        app.post("/register")
            .from("/register")
            .form(sign_up("Ada", "ada@example.com", password, confirmation))
            .follow_redirects()
            .await
            .assert_see("Create account")
            .assert_see("field-error");
    }

    assert!(
        User::first_where(User::email.eq("ada@example.com"))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn signed_in_users_skip_registration(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Ada",
        email: "ada@example.com",
        password: "analytical-engine"
    })
    .await?;

    app.get("/register")
        .acting_as(&user)
        .await
        .assert_redirect_to("/map");

    Ok(())
}

#[laravel::test(app = registration_closed)]
async fn registration_can_be_closed(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_ok()
        .assert_dont_see("href=\"/register\"");
    app.get("/register").await.assert_not_found();
    app.post("/register")
        .form(sign_up(
            "Ada",
            "ada@example.com",
            "analytical-engine",
            "analytical-engine",
        ))
        .await
        .assert_not_found();

    assert!(
        User::first_where(User::email.eq("ada@example.com"))
            .await?
            .is_none()
    );

    Ok(())
}
