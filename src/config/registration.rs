use laravel::config::Section;
use serde::Serialize;

/// Self-service sign-up. On by default; set `REGISTRATION_ENABLED=false` to
/// close it, for example on a hosted environment that should only have the
/// demo account. Closed registration answers `404` and hides the link.
#[derive(Clone, Debug, Section, Serialize)]
pub struct Registration {
    #[env("REGISTRATION_ENABLED", default = true)]
    pub enabled: bool,
}
