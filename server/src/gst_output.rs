use std::{
    collections::VecDeque,
    os::fd::AsRawFd,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use color_eyre::eyre::{OptionExt, Result, bail, eyre};
use futures::StreamExt;
use gst::prelude::*;
use gstreamer as gst;
use scrolling_media::{H264Encoder, H264Settings, OutputTarget};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
};

pub(crate) struct Mp4Output<'a> {
    pub speed_preset: &'a str,
    pub crf: u32,
    pub with_audio: bool,
    pub right_padding: u32,
}

impl Mp4Output<'_> {
    pub(crate) async fn render(
        self,
        mut cmd: Command,
        output: &Path,
        progress: &AtomicU64,
        audio_input_index: usize,
        filter_graph: &str,
    ) -> Result<()> {
        // Matroska carries both tracks through one pipe. I420 rows in GStreamer
        // require four-byte alignment, including the half-width chroma rows.
        let filter = format!(
            "{filter_graph};[out]format=yuv420p,pad=iw+{}:ih[pipe_video]",
            self.right_padding
        );
        cmd.args(["-filter_complex", &filter, "-map", "[pipe_video]"]);
        if self.with_audio {
            cmd.args([
                "-map",
                &format!("{audio_input_index}:a"),
                "-c:a",
                "pcm_f32le",
            ]);
        }
        cmd.args([
            "-c:v",
            "rawvideo",
            "-f",
            "matroska",
            "-loglevel",
            "error",
            "-nostats",
            "-progress",
            "pipe:2",
            "pipe:1",
        ]);
        cmd.kill_on_drop(true);
        cmd.stdin(std::process::Stdio::null());

        tokio::task::spawn_blocking(gst::init).await??;
        let partial = output.with_extension("mp4.part");
        let (pipeline, source) = self.build_pipeline(&partial)?;
        tracing::info!("starting GStreamer MP4 export");
        let result = async {
            let mut child = cmd.spawn()?;
            let stdout = child
                .stdout
                .take()
                .ok_or_eyre("FFmpeg video pipe unavailable")?;
            source.set_property("fd", stdout.as_raw_fd());
            let pipeline = RunningPipeline(pipeline);
            tokio::try_join!(
                pipeline.wait_for_eos(),
                wait_for_ffmpeg(&mut child, progress)
            )?;
            drop(pipeline);
            tokio::fs::rename(&partial, output).await?;
            tracing::info!("GStreamer MP4 export completed");
            Ok(())
        }
        .await;
        if result.is_err() {
            let _ = tokio::fs::remove_file(&partial).await;
        }
        result
    }

    fn build_pipeline(&self, path: &Path) -> Result<(gst::Pipeline, gst::Element)> {
        let pipeline = gst::Pipeline::new();
        let source = element("fdsrc")?;
        let demuxer = element("matroskademux")?;
        let video_queue = element("queue")?;
        let crop = element("videocrop")?;
        crop.set_property("right", self.right_padding as i32);
        pipeline.add_many([&source, &demuxer, &video_queue, &crop])?;
        source.link(&demuxer)?;
        video_queue.link(&crop)?;

        let audio_queue = if self.with_audio {
            let queue = element("queue")?;
            // Let x264 fill its lookahead while the demuxer emits audio.
            queue.set_property("max-size-time", 10_000_000_000u64);
            queue.set_property("max-size-buffers", 0u32);
            queue.set_property("max-size-bytes", 0u32);
            pipeline.add(&queue)?;
            Some(queue)
        } else {
            None
        };
        let audio_src = audio_queue.as_ref().map(src_pad).transpose()?;

        scrolling_media::attach_output(
            &pipeline,
            &src_pad(&crop)?,
            audio_src.as_ref(),
            H264Settings {
                encoder: H264Encoder::X264Quality {
                    speed_preset: self.speed_preset,
                    crf: self.crf,
                },
                keyframe_interval: 250,
            },
            OutputTarget::Mp4 { path },
        )
        .map_err(|error| eyre!("{error}"))?;

        let video_sink = video_queue
            .static_pad("sink")
            .ok_or_eyre("video queue has no sink")?;
        let audio_sink = audio_queue.and_then(|queue| queue.static_pad("sink"));
        demuxer.connect_pad_added(move |demuxer, pad| {
            let sink = match pad.name().as_str() {
                "video_0" => Some(&video_sink),
                "audio_0" => audio_sink.as_ref(),
                _ => None,
            };
            if let Some(sink) = sink
                && let Err(error) = pad.link(sink)
            {
                gst::element_error!(
                    demuxer,
                    gst::CoreError::Negotiation,
                    ("Could not link FFmpeg media: {error}")
                );
            }
        });
        Ok((pipeline, source))
    }
}

fn element(factory: &str) -> Result<gst::Element> {
    gst::ElementFactory::make(factory)
        .build()
        .map_err(|error| eyre!("Could not create GStreamer element {factory}: {error}"))
}

fn src_pad(element: &gst::Element) -> Result<gst::Pad> {
    element
        .static_pad("src")
        .ok_or_else(|| eyre!("{} has no source pad", element.name()))
}

struct RunningPipeline(gst::Pipeline);

impl RunningPipeline {
    async fn wait_for_eos(&self) -> Result<()> {
        let bus = self.0.bus().ok_or_eyre("GStreamer pipeline has no bus")?;
        let mut messages = bus.stream_filtered(&[gst::MessageType::Error, gst::MessageType::Eos]);
        self.0.set_state(gst::State::Playing)?;
        let message = messages
            .next()
            .await
            .ok_or_eyre("GStreamer pipeline stopped before EOS")?;
        match message.view() {
            gst::MessageView::Error(error) => {
                let element = error.src().map(|source| source.path_string());
                bail!(
                    "GStreamer output failed at {element:?}: {} ({:?})",
                    error.error(),
                    error.debug()
                );
            }
            _ => Ok(()),
        }
    }
}

impl Drop for RunningPipeline {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}

async fn wait_for_ffmpeg(child: &mut Child, progress: &AtomicU64) -> Result<()> {
    let stderr = child
        .stderr
        .take()
        .ok_or_eyre("FFmpeg diagnostics unavailable")?;
    let mut lines = BufReader::new(stderr).lines();
    let mut diagnostics = VecDeque::with_capacity(32);
    while let Some(line) = lines.next_line().await? {
        if let Some(value) = line.strip_prefix("out_time_us=")
            && let Ok(us) = value.parse()
        {
            progress.store(us, Ordering::Relaxed);
        }
        // Keep the most recent messages, including any FFmpeg errors.
        if diagnostics.len() == 32 {
            diagnostics.pop_front();
        }
        diagnostics.push_back(line);
    }
    let status = child.wait().await?;
    if !status.success() {
        bail!(
            "FFmpeg composition failed ({status}):\n{}",
            diagnostics.make_contiguous().join("\n")
        );
    }
    Ok(())
}
