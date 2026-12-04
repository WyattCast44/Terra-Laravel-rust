use laravel::auth::Auth;
use laravel::config::Section;
use laravel::hash::Password;
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::ValidRequest;
use laravel::view::View;

use crate::config::registration::Registration;
use crate::http::handlers::map;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
}

/// The sign-in form.
#[laravel::auth::page(login)]
pub async fn show_login(registration: Section<Registration>) -> View {
    view(
        "auth.login",
        data! { registration_enabled => registration.enabled },
    )
}

/// Check the credentials, then send the user to the page they asked for.
/// Failed attempts are limited to five a minute per email and address.
pub async fn login(auth: Auth<User>, login: ValidRequest<Login>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("login:{}|{}", login.email, login.request().ip());

    rate_limit::check(&key, limit).await??;

    if let Err(error) = auth.attempt(&login.email, &login.password).await {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(map::show, ()))
}

pub async fn logout(auth: Auth<User>) -> laravel::Result<Redirect> {
    auth.logout().await?;

    Ok(Redirect::to("/login"))
}

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// The sign-up form.
pub async fn show_register(registration: Section<Registration>) -> laravel::Result<View> {
    if !registration.enabled {
        laravel::abort!(404);
    }

    Ok(view("auth.register", ()))
}

/// Create an account in this environment and sign it in. Accounts are local
/// to each environment: one made on the hosted app doesn't exist on the
/// desktop, and the other way round. Limited to five sign-ups an hour per
/// address.
pub async fn register(
    auth: Auth<User>,
    registration: Section<Registration>,
    form: ValidRequest<Register>,
) -> laravel::Result<Redirect> {
    if !registration.enabled {
        laravel::abort!(404);
    }

    let limit = Limit::per_hour(5);
    let key = format!("register:{}", form.request().ip());
    rate_limit::check(&key, limit).await??;

    let user = create!(User {
        name: form.name.trim(),
        email: &form.email,
        password: &form.password,
    })
    .await?;

    rate_limit::hit(&key, limit).await?;
    auth.login(&user).await?;

    Ok(Redirect::to("/map"))
}
