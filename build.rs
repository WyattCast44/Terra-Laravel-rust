// Rebuild when migrations are added or removed, since `migrations!` embeds
// the directory at compile time.
fn main() {
    println!("cargo::rerun-if-changed=database/migrations");
}
