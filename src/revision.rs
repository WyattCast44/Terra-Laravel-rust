//! The source revision this build came from: a 12-character commit, with
//! `-modified` when the checkout had uncommitted changes, or `unknown` when
//! the builder had no Git history and `TERRA_REVISION` wasn't set.

pub const REVISION: &str = env!("TERRA_REVISION");
