use std::path::{Path, PathBuf};

use color_eyre::Result;
use color_eyre::eyre::bail;

#[tracing::instrument(skip_all, err)]
pub async fn download_song(url: &str, dest_dir: &Path) -> Result<PathBuf> {
    let output = tokio::process::Command::new("yt-dlp")
        .args([
            "--ignore-config",
            "--no-playlist",
            "-f",
            "bestaudio/best",
            "--print",
            "after_move:filepath",
            "-o",
        ])
        .arg(dest_dir.join("song.%(ext)s"))
        .args(["--", url])
        .kill_on_drop(true)
        .output()
        .await?;
    if !output.status.success() {
        bail!(
            "Song download failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let path = PathBuf::from(String::from_utf8(output.stdout)?.trim());
    if !path.is_file() {
        bail!("Song download produced no file");
    }
    Ok(path)
}
