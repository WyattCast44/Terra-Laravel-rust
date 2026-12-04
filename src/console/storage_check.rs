use laravel::console::{Console, command};
use laravel::storage;

/// Check that the `archives` disk can write, read and delete a file.
///
/// Run it after a Laravel Cloud deploy to confirm the private bucket is
/// attached, and twice across a redeploy with `--keep` to confirm files
/// persist.
#[command("terra:storage-check")]
pub async fn storage_check(
    /// Leave the probe file in place, and report whether one was already there.
    #[arg(long)]
    keep: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let disk = storage::disk("archives")?;
    let path = "_terra/storage-check.txt";

    let existed = disk.exists(path).await?;
    if existed {
        let previous = disk.get(path).await?;
        console.info(format!(
            "Found a probe from an earlier run: {}",
            String::from_utf8_lossy(&previous).trim()
        ));
    }

    let stamp = format!("written {}", laravel::now());
    disk.put(path, stamp.as_bytes()).await?;

    let read_back = disk.get(path).await?;
    if read_back != stamp.as_bytes() {
        console.error("The archives disk returned different bytes than were written.");
        return Ok(());
    }

    if keep {
        console.success(format!("The archives disk works. Probe kept at {path}."));
    } else {
        disk.delete(path).await?;
        console.success("The archives disk can write, read and delete files.");
    }

    Ok(())
}
