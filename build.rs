use std::process::Command;

fn main() {
    // Rebuild when migrations are added or removed, since `migrations!` embeds
    // the directory at compile time.
    println!("cargo::rerun-if-changed=database/migrations");

    // The source revision this binary was built from, shown in the app and by
    // `terra terra:about`, so the hosted and desktop builds can be matched.
    // Set TERRA_REVISION to override it, for a builder without `.git`.
    println!("cargo::rerun-if-env-changed=TERRA_REVISION");
    println!("cargo::rerun-if-changed=.git/HEAD");
    println!("cargo::rerun-if-changed=.git/index");
    println!("cargo::rustc-env=TERRA_REVISION={}", revision());
}

fn revision() -> String {
    if let Ok(revision) = std::env::var("TERRA_REVISION")
        && !revision.trim().is_empty()
    {
        return revision.trim().to_owned();
    }

    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };

    let Some(commit) = git(&["rev-parse", "--short=12", "HEAD"]) else {
        return "unknown".to_owned();
    };

    // Uncommitted changes to tracked files mean the build isn't exactly the
    // commit, so say so.
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"])
        .is_some_and(|status| !status.is_empty());

    if dirty {
        format!("{commit}-modified")
    } else {
        commit
    }
}
