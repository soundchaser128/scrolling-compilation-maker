use crate::{
    timeline::ScrollTimeline,
    types::{ClipInfo, EncodingArgs, ScrollEasing},
};
use color_eyre::{Result, eyre::bail};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Text {
    Performers,
    Tags,
}

fn build_filter_graph(
    clips: &[ClipInfo],
    timeline: &ScrollTimeline,
    viewport_height: u32,
    text: Option<Text>,
) -> String {
    let n = clips.len();
    let mut parts = Vec::new();

    // Scale each input to the target height, optionally crop to aspect ratio,
    // with optional performer name overlay
    for (i, clip) in clips.iter().enumerate() {
        let mut chain = format!(
            "[{i}:v]fps=30,scale={w}:{h},setpts=PTS-STARTPTS",
            w = clip.scaled_width,
            h = viewport_height,
        );
        // Hold the first frame until entrance, so the selected source start is
        // the first frame seen instead of an arbitrary phase of a looping input.
        let enter = timeline.entrance_seconds[i];
        if enter > 0.0 && !clip.is_image {
            chain.push_str(&format!(",tpad=start_mode=clone:start_duration={enter:.6}"));
        }
        // Center-crop wider clips to the target aspect ratio
        if clip.output_width < clip.scaled_width {
            let cw = clip.output_width;
            chain.push_str(&format!(",crop={cw}:{viewport_height}:(iw-{cw})/2:0"));
        }
        if let Some(text) = text {
            let text = match text {
                Text::Performers => clip.performers.join(", "),
                Text::Tags => clip.tags.join(", "),
            };
            let text = escape_drawtext(&text);
            chain.push_str(&format!(
                ",drawtext=text='{text}':fontsize=24:fontcolor=white:\
                 borderw=2:bordercolor=black:\
                 x=(w-text_w)/2:y=h-text_h-20"
            ));
        }
        chain.push_str(&format!("[v{i}]"));
        parts.push(chain);
    }

    // Stack all videos horizontally
    let inputs: String = (0..n).map(|i| format!("[v{i}]")).collect();
    parts.push(format!("{inputs}hstack=inputs={n}[canvas]"));

    // Crop with scrolling offset
    let viewport_width = timeline.viewport_width;
    let max_offset = timeline.max_offset;
    let d = timeline.duration_secs;
    let p = format!("min(t/{d},1)");
    let offset_expr = match timeline.easing {
        ScrollEasing::Linear => {
            format!("{p}*{max_offset}")
        }
        ScrollEasing::Ease => {
            // Blend of linear and smoothstep so the scroll never fully stops,
            // just slows to ~30% of max speed at start/end.
            let ease = 0.7; // 0 = fully linear, 1 = full smoothstep
            let lin = 1.0 - ease;
            let ss = format!("{p}*{p}*(3-2*{p})");
            format!("({lin}*{p}+{ease}*{ss})*{max_offset}")
        }
    };
    parts.push(format!(
        "[canvas]crop={viewport_width}:{viewport_height}:\
         'min({offset_expr},{max_offset})':0[out]"
    ));

    parts.join(";\n")
}

/// Escape special characters for ffmpeg's drawtext filter.
/// Colons, backslashes, and single quotes need escaping.
fn escape_drawtext(text: &str) -> String {
    text.replace('\\', "\\\\\\\\")
        .replace(':', "\\:")
        .replace('\'', "'\\\\\\''")
}

#[tracing::instrument(err)]
pub fn check_ffmpeg() -> Result<()> {
    let output = Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    match output {
        Ok(status) if status.success() => Ok(()),
        _ => bail!("ffmpeg not found. Please install ffmpeg and ensure it's in your PATH."),
    }
}

/// Trim a remote clip to [start_ms, end_ms] via stream copy into a local segment.
#[tracing::instrument(skip_all, fields(start_ms, end_ms), err)]
pub async fn trim_clip(url: &str, start_ms: u64, end_ms: u64, out: &Path) -> Result<()> {
    let start = format!("{:.3}", start_ms as f64 / 1000.0);
    let end = format!("{:.3}", end_ms as f64 / 1000.0);
    let output = tokio::process::Command::new("ffmpeg")
        .arg("-ss")
        .arg(&start)
        .arg("-to")
        .arg(&end)
        .arg("-i")
        .arg(url)
        .arg("-c")
        .arg("copy")
        .arg("-avoid_negative_ts")
        .arg("make_zero")
        .arg("-y")
        .arg(out)
        .output()
        .await?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy_owned(output.stderr);
        bail!("ffmpeg trim failed for {url}.\nerror output: {stderr}");
    }
    Ok(())
}

pub struct RenderParams {
    pub clips: Vec<ClipInfo>,
    pub output: PathBuf,
    pub viewport_width: u32,
    pub viewport_height: u32,
    pub duration_secs: u32,
    pub encoding: EncodingArgs,
    pub text: Option<Text>,
    pub audio_path: Option<PathBuf>,
    pub easing: ScrollEasing,
    /// out_time in microseconds, updated as ffmpeg reports progress
    pub progress: Arc<AtomicU64>,
}
#[tracing::instrument(
    skip_all,
    fields(
        clip_count = params.clips.len(),
        duration_secs = params.duration_secs,
        width = params.viewport_width,
        height = params.viewport_height
    ),
    err
)]
pub async fn render(params: RenderParams) -> Result<()> {
    let RenderParams {
        clips,
        output,
        viewport_width,
        viewport_height,
        duration_secs,
        encoding,
        text,
        audio_path,
        easing,
        progress,
    } = params;

    let timeline = ScrollTimeline::new(&clips, viewport_width, duration_secs, easing)?;
    let filter_graph = build_filter_graph(&clips, &timeline, viewport_height, text);

    #[cfg(unix)]
    let shared_output = match encoding.preset_args.as_slice() {
        [flag, preset]
            if encoding.codec == "libx264"
                && flag == "-preset"
                && viewport_width >= 16
                && viewport_height >= 16
                && viewport_width.is_multiple_of(2)
                && viewport_height.is_multiple_of(2) =>
        {
            Some(crate::gst_output::Mp4Output {
                speed_preset: preset,
                crf: encoding.quality_value,
                with_audio: audio_path.is_some(),
                right_padding: viewport_width.next_multiple_of(8) - viewport_width,
            })
        }
        _ => None,
    };
    tracing::debug!("built ffmpeg filter graph");

    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

    for clip in &clips {
        if clip.is_image {
            cmd.arg("-loop").arg("1");
        } else {
            cmd.arg("-stream_loop").arg("-1");
        }
        cmd.arg("-i").arg(&clip.path);
    }

    let audio_input_index = clips.len();
    if let Some(audio) = &audio_path {
        cmd.arg("-stream_loop").arg("-1").arg("-i").arg(audio);
    }

    cmd.arg("-t").arg(duration_secs.to_string());

    #[cfg(unix)]
    if let Some(shared_output) = shared_output {
        return shared_output
            .render(cmd, &output, &progress, audio_input_index, &filter_graph)
            .await;
    }

    cmd.arg("-filter_complex").arg(&filter_graph);
    cmd.arg("-map").arg("[out]");
    if audio_path.is_some() {
        cmd.arg("-map").arg(format!("{audio_input_index}:a"));
        cmd.arg("-c:a").arg("aac");
    } else {
        cmd.arg("-an");
    }
    cmd.arg("-c:v").arg(&encoding.codec);
    for arg in &encoding.preset_args {
        cmd.arg(arg);
    }
    cmd.arg(encoding.quality_flag)
        .arg(encoding.quality_value.to_string());
    cmd.arg("-y").arg("-progress").arg("-").arg("-nostats");
    cmd.arg(&output);

    tracing::info!("starting ffmpeg render");
    let mut child = cmd.spawn()?;
    let stderr = child.stderr.take().unwrap();
    let stderr_task = tokio::spawn(async move {
        use tokio::io::AsyncReadExt;

        let mut stderr = stderr;
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf).await;
        buf
    });
    let stdout = child.stdout.take().unwrap();
    let mut lines = BufReader::new(stdout).lines();
    while let Some(line) = lines.next_line().await? {
        if let Some(rest) = line.strip_prefix("out_time_us=") {
            if let Ok(us) = rest.parse::<u64>() {
                progress.store(us, Ordering::Relaxed);
            }
        }
    }
    let status = child.wait().await?;
    if !status.success() {
        let buf = stderr_task.await.unwrap_or_default();
        bail!("ffmpeg failed ({status}):\n{buf}");
    }
    tracing::info!("ffmpeg render completed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn software_h264_export_writes_the_compilation_with_or_without_music() {
        use crate::types::{Codec, Effort, Quality};

        let directory = tempfile::tempdir().unwrap();
        let clip_path = directory.path().join("clip.mkv");
        let song_path = directory.path().join("song.wav");
        for (source, path) in [
            ("testsrc2=size=128x98:rate=30:duration=0.5", &clip_path),
            ("sine=frequency=440:duration=0.5", &song_path),
        ] {
            let status = Command::new("ffmpeg")
                .args(["-v", "error", "-f", "lavfi", "-i", source])
                .arg(path)
                .status()
                .unwrap();
            assert!(status.success());
        }
        let clip = || ClipInfo {
            path: clip_path.to_str().unwrap().into(),
            scaled_width: 128,
            output_width: 128,
            performers: vec![],
            tags: vec![],
            popularity: 0.0,
            is_image: false,
        };

        for with_music in [false, true] {
            let output = directory.path().join(format!("music-{with_music}.mp4"));
            let progress = Arc::new(AtomicU64::new(0));
            tokio::time::timeout(
                std::time::Duration::from_secs(30),
                render(RenderParams {
                    clips: vec![clip(), clip()],
                    output: output.clone(),
                    viewport_width: 162,
                    viewport_height: 98,
                    duration_secs: 3,
                    encoding: EncodingArgs::new(&Codec::X264, &Quality::High, &Effort::High, false),
                    text: None,
                    audio_path: with_music.then(|| song_path.clone()),
                    easing: ScrollEasing::Ease,
                    progress: progress.clone(),
                }),
            )
            .await
            .expect("software H.264 render stalled")
            .unwrap();

            let probe = Command::new("ffprobe")
                .args(["-v", "error", "-show_streams", "-of", "json"])
                .arg(&output)
                .output()
                .unwrap();
            assert!(probe.status.success());
            let probe: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
            let streams = probe["streams"].as_array().unwrap();
            let video = &streams[0];
            assert_eq!(video["codec_name"], "h264");
            assert_eq!(video["width"], 162);
            assert_eq!(video["height"], 98);
            assert_eq!(video["nb_frames"], "90");
            assert_eq!(streams.len(), if with_music { 2 } else { 1 });
            if with_music {
                assert_eq!(streams[1]["codec_name"], "aac");
            }
            assert!(progress.load(Ordering::Relaxed) >= 2_900_000);
            assert!(!output.with_extension("mp4.part").exists());
        }
    }

    #[test]
    fn later_clips_start_playing_at_entrance() {
        let clips: Vec<_> = (0..4)
            .map(|_| ClipInfo {
                path: "clip.mp4".into(),
                scaled_width: 100,
                output_width: 100,
                performers: vec![],
                tags: vec![],
                popularity: 0.0,
                is_image: false,
            })
            .collect();
        let timeline = ScrollTimeline::new(&clips, 100, 60, ScrollEasing::Linear).unwrap();
        let graph = build_filter_graph(&clips, &timeline, 100, None);
        assert!(graph.contains("tpad=start_mode=clone:start_duration=20.000000[v2]"));
        assert!(graph.contains("tpad=start_mode=clone:start_duration=40.000000[v3]"));
        assert!(!graph.contains("start_duration=0.000000"));
    }

    #[test]
    fn filter_graph_stacks_and_scrolls_selected_clips() {
        let clip = || ClipInfo {
            path: "clip.mp4".into(),
            scaled_width: 100,
            output_width: 80,
            performers: vec![],
            tags: vec![],
            popularity: 0.0,
            is_image: false,
        };
        let clips = [clip(), clip()];
        let timeline = ScrollTimeline::new(&clips, 64, 60, ScrollEasing::Linear).unwrap();
        let graph = build_filter_graph(&clips, &timeline, 128, None);
        assert!(graph.contains("[v0][v1]hstack=inputs=2"));
        assert!(graph.contains("crop=80:128"));
        assert!(graph.contains("min(t/60,1)*96"));
    }
}
