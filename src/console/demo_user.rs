use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::models::User;

/// Create the demo account for this environment, or reset its password.
///
/// Each environment provisions its own account: the hosted app on Laravel
/// Cloud and the desktop app on first launch, with no network needed. The
/// email and password come from the arguments, or else from
/// `DEMO_USER_EMAIL` and `DEMO_USER_PASSWORD`.
#[command("terra:demo-user")]
pub async fn demo_user(
    /// The account's email address. Defaults to `DEMO_USER_EMAIL`.
    #[arg(long)]
    email: Option<String>,
    /// The account's password. Defaults to `DEMO_USER_PASSWORD`.
    #[arg(long)]
    password: Option<String>,
    /// The display name.
    #[arg(long, default_value = "Terra Demo")]
    name: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let Some(email) = email.or_else(|| std::env::var("DEMO_USER_EMAIL").ok()) else {
        console.error("Pass --email or set DEMO_USER_EMAIL.");
        return Ok(());
    };
    let Some(password) = password.or_else(|| std::env::var("DEMO_USER_PASSWORD").ok()) else {
        console.error("Pass --password or set DEMO_USER_PASSWORD.");
        return Ok(());
    };

    let email = email.trim().to_lowercase();

    if password.len() < 8 {
        console.error("Use a password of at least 8 characters.");
        return Ok(());
    }

    match User::first_where(User::email.eq(&email)).await? {
        Some(mut user) => {
            update!(user {
                name: &name,
                password: &password
            })
            .await?;
            console.success(format!("Reset the demo account {email}."));
        }
        None => {
            create!(User {
                name: &name,
                email: &email,
                password: &password
            })
            .await?;
            console.success(format!("Created the demo account {email}."));
        }
    }

    Ok(())
}
