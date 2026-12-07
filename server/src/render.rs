mod decode;
mod encoding;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use color_eyre::eyre::{OptionExt, Result, WrapErr, bail, ensure, eyre};
use decode::{AUDIO_RATE, AudioDecoder, VideoDecoder};
pub use encoding::ExportEncoding;
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app::AppSrc;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::timeline::ScrollTimeline;
use crate::types::{ClipInfo, ScrollEasing};

const FPS: u32 = 30;
const FRAME_QUEUE: u64 = 4;
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Text {
    Performers,
    Tags,
    Index,
}

pub enum RenderMode {
    Export {
        path: PathBuf,
        encoding: ExportEncoding,
    },
    Preview(PathBuf),
}

pub struct RenderParams {
    pub clips: Vec<ClipInfo>,
    pub mode: RenderMode,
    pub width: u32,
    pub height: u32,
    pub duration_secs: u32,
    pub audio: Option<PathBuf>,
    pub easing: ScrollEasing,
    pub progress: Arc<AtomicU64>,
    pub cancel: CancellationToken,
}

struct Tile {
    clip: ClipInfo,
    left: u32,
    decoder: Option<VideoDecoder>,
}

pub fn render(params: RenderParams) -> Result<()> {
    let timeline = ScrollTimeline::new(
        &params.clips,
        params.width,
        params.duration_secs,
        params.easing,
    )?;
    let mut left = 0;
    let mut tiles: Vec<_> = params
        .clips
        .into_iter()
        .map(|clip| {
            let tile = Tile {
                left,
                clip,
                decoder: None,
            };
            left += tile.clip.output_width;
            tile
        })
        .collect();
    let mut music = params
        .audio
        .as_ref()
        .map(|path| {
            let uri = gst::glib::filename_to_uri(&std::path::absolute(path)?, None)?;
            AudioDecoder::new(uri.as_str())
        })
        .transpose()?;

    let output = Output::new(params.width, params.height, &params.mode, music.is_some())?;
    let frame_count = params.duration_secs * FPS;
    let viewport_width = params.width;
    let height = params.height as usize;
    let stride = viewport_width as usize * 4;

    for index in 0..frame_count {
        ensure!(!params.cancel.is_cancelled(), "Render canceled");
        let timestamp = frame_time(index);
        let duration = frame_time(index + 1) - timestamp;
        let seconds = f64::from(index) / f64::from(FPS);
        let offset = timeline.offset_at(seconds);
        let mut frame = vec![0; stride * height];

        for (tile, entrance) in tiles.iter_mut().zip(&timeline.entrance_seconds) {
            let right = tile.left + tile.clip.output_width;
            let visible_left = tile.left.max(offset);
            let visible_right = right.min(offset + viewport_width);
            if visible_left >= visible_right {
                if right <= offset {
                    tile.decoder = None;
                }
                continue;
            }

            let result = (|| {
                if tile.decoder.is_none() {
                    tile.decoder = Some(VideoDecoder::new(
                        &tile.clip,
                        params.height,
                        &params.cancel,
                    )?);
                }
                let elapsed = ((seconds - entrance).max(0.0) * 1_000_000_000.0) as u64;
                let sample = tile
                    .decoder
                    .as_mut()
                    .unwrap()
                    .frame(elapsed, &params.cancel)?;
                let map = sample.map_readable()?;
                let src_stride = tile.clip.output_width as usize * 4;
                ensure!(
                    map.size() >= src_stride * height,
                    "Decoded frame is smaller than the tile"
                );
                let src_x = (visible_left - tile.left) as usize * 4;
                let dst_x = (visible_left - offset) as usize * 4;
                let size = (visible_right - visible_left) as usize * 4;
                for (src, dst) in map
                    .as_slice()
                    .chunks_exact(src_stride)
                    .zip(frame.chunks_exact_mut(stride))
                {
                    dst[dst_x..dst_x + size].copy_from_slice(&src[src_x..src_x + size]);
                }
                Ok::<_, color_eyre::Report>(())
            })();
            result.wrap_err_with(|| format!("Could not render clip {}", tile.clip.uri))?;
        }

        output.push(&output.video, frame, timestamp, duration, &params.cancel)?;
        if let (Some(music), Some(audio)) = (&mut music, &output.audio) {
            let pcm = music.read((AUDIO_RATE / FPS) as usize, &params.cancel)?;
            output.push(audio, pcm, timestamp, duration, &params.cancel)?;
        }
        params
            .progress
            .store((timestamp + duration).useconds(), Ordering::Relaxed);
    }

    output.finish(&params.cancel)
}

fn frame_time(index: u32) -> gst::ClockTime {
    gst::ClockTime::from_nseconds(
        u64::from(index) * gst::ClockTime::SECOND.nseconds() / u64::from(FPS),
    )
}

struct ActiveElement(gst::Element);

impl Drop for ActiveElement {
    fn drop(&mut self) {
        let _ = self.0.set_state(gst::State::Null);
    }
}

fn element(factory: &str) -> Result<gst::Element> {
    gst::ElementFactory::make(factory)
        .build()
        .wrap_err_with(|| format!("GStreamer element {factory} is unavailable"))
}

fn src_pad(element: &gst::Element) -> Result<gst::Pad> {
    element
        .static_pad("src")
        .ok_or_eyre("GStreamer element has no source pad")
}

fn check_bus(bus: &gst::Bus) -> Result<bool> {
    if let Some(message) = bus.pop_filtered(&[gst::MessageType::Error, gst::MessageType::Eos]) {
        match message.view() {
            gst::MessageView::Error(error) => {
                let name = error.src().map(|source| source.path_string());
                bail!(
                    "GStreamer error at {name:?}: {} ({:?})",
                    error.error(),
                    error.debug()
                );
            }
            gst::MessageView::Eos(_) => return Ok(true),
            _ => {}
        }
    }
    Ok(false)
}

struct Output {
    _pipeline: ActiveElement,
    bus: gst::Bus,
    video: AppSrc,
    audio: Option<AppSrc>,
}

impl Output {
    fn new(width: u32, height: u32, mode: &RenderMode, with_audio: bool) -> Result<Self> {
        let pipeline = gst::Pipeline::new();
        let guard = ActiveElement(pipeline.clone().upcast());
        let video = appsrc(&video_caps(width, height))?;
        pipeline.add(&video)?;

        let video_pad = if matches!(mode, RenderMode::Preview(_)) && width.max(height) > 720 {
            let scale = element("videoscale")?;
            let caps = element("capsfilter")?;
            let dimension = |size: u32| (size * 720 / width.max(height)).max(16) & !1;
            caps.set_property("caps", video_caps(dimension(width), dimension(height)));
            pipeline.add_many([&scale, &caps])?;
            video.link(&scale)?;
            scale.link(&caps)?;
            src_pad(&caps)?
        } else {
            src_pad(video.upcast_ref())?
        };

        let audio = if with_audio {
            let caps = gst::Caps::builder("audio/x-raw")
                .field("format", "F32LE")
                .field("channels", 2i32)
                .field("rate", AUDIO_RATE as i32)
                .field("layout", "interleaved")
                .build();
            let audio = appsrc(&caps)?;
            pipeline.add(&audio)?;
            Some(audio)
        } else {
            None
        };
        let audio_pad = audio
            .as_ref()
            .map(|audio| src_pad(audio.upcast_ref()))
            .transpose()?;
        encoding::attach(&pipeline, &video_pad, audio_pad.as_ref(), mode)?;
        let bus = pipeline.bus().ok_or_eyre("Output pipeline has no bus")?;
        pipeline.set_state(gst::State::Playing)?;
        Ok(Self {
            _pipeline: guard,
            bus,
            video,
            audio,
        })
    }

    fn push(
        &self,
        source: &AppSrc,
        bytes: Vec<u8>,
        pts: gst::ClockTime,
        duration: gst::ClockTime,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let deadline = Instant::now() + STALL_TIMEOUT;
        loop {
            ensure!(!cancel.is_cancelled(), "Render canceled");
            ensure!(
                !check_bus(&self.bus)?,
                "Output closed before the render finished"
            );
            if source.current_level_bytes() < bytes.len() as u64 * FRAME_QUEUE {
                break;
            }
            ensure!(Instant::now() < deadline, "Output stopped consuming frames");
            thread::sleep(Duration::from_millis(2));
        }
        let mut buffer = gst::Buffer::from_mut_slice(bytes);
        let metadata = buffer
            .get_mut()
            .ok_or_eyre("Could not set output timestamp")?;
        metadata.set_pts(pts);
        metadata.set_duration(duration);
        source.push_buffer(buffer)?;
        Ok(())
    }

    fn finish(&self, cancel: &CancellationToken) -> Result<()> {
        self.video.end_of_stream()?;
        if let Some(audio) = &self.audio {
            audio.end_of_stream()?;
        }
        let deadline = Instant::now() + STALL_TIMEOUT;
        loop {
            ensure!(!cancel.is_cancelled(), "Render canceled");
            if check_bus(&self.bus)? {
                return Ok(());
            }
            ensure!(
                Instant::now() < deadline,
                "Output did not finalize after EOS"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn appsrc(caps: &gst::Caps) -> Result<AppSrc> {
    let src = element("appsrc")?
        .downcast::<AppSrc>()
        .map_err(|_| eyre!("Invalid appsrc"))?;
    src.set_caps(Some(caps));
    src.set_format(gst::Format::Time);
    src.set_max_bytes(0);
    Ok(src)
}

fn video_caps(width: u32, height: u32) -> gst::Caps {
    gst::Caps::builder("video/x-raw")
        .field("format", "RGBA")
        .field("width", width as i32)
        .field("height", height as i32)
        .field("framerate", gst::Fraction::new(FPS as i32, 1))
        .field("pixel-aspect-ratio", gst::Fraction::new(1, 1))
        .build()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::types::{Codec, Effort, Quality, TextOverlay};

    fn fixture(description: &str, path: &Path) {
        let pipeline = gst::parse::launch(description).unwrap();
        let pipeline = pipeline.downcast::<gst::Pipeline>().unwrap();
        pipeline
            .by_name("output")
            .unwrap()
            .set_property("location", path.to_str());
        let bus = pipeline.bus().unwrap();
        let guard = ActiveElement(pipeline.clone().upcast());
        pipeline.set_state(gst::State::Playing).unwrap();
        let message = bus
            .timed_pop_filtered(
                gst::ClockTime::from_seconds(10),
                &[gst::MessageType::Error, gst::MessageType::Eos],
            )
            .unwrap();
        drop(guard);
        assert!(
            matches!(message.view(), gst::MessageView::Eos(_)),
            "{message:?}"
        );
    }

    fn uri(path: &Path) -> String {
        gst::glib::filename_to_uri(path, None).unwrap().to_string()
    }

    #[test]
    fn fixed_size_overlay_has_the_same_text_height_across_clip_widths() {
        gst::init().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let image = directory.path().join("black.png");
        fixture(
            "videotestsrc num-buffers=1 pattern=black ! video/x-raw,width=320,height=180 ! pngenc ! filesink name=output",
            &image,
        );

        let text_height = |width| {
            let clip = ClipInfo {
                uri: uri(&image),
                scaled_width: width,
                output_width: width,
                start_ms: 0,
                end_ms: 0,
                overlay: Some(TextOverlay {
                    text: "2".to_string(),
                    font_size: 36,
                }),
                is_image: true,
            };
            let cancel = CancellationToken::new();
            let mut decoder = VideoDecoder::new(&clip, 180, &cancel).unwrap();
            let frame = decoder.frame(0, &cancel).unwrap();
            let pixels = frame.map_readable().unwrap();
            pixels
                .as_slice()
                .chunks_exact(width as usize * 4)
                .filter(|row| row.chunks_exact(4).any(|pixel| pixel[0] > 128))
                .count()
        };

        let narrow_height = text_height(320);
        assert!(narrow_height > 0);
        assert_eq!(narrow_height, text_height(960));
    }

    #[test]
    fn native_timeline_writes_mp4_and_hls_with_looped_clips_and_music() {
        gst::init().unwrap();
        let directory = tempfile::tempdir().unwrap();
        let video = directory.path().join("clip.mp4");
        let image = directory.path().join("image.png");
        let audio = directory.path().join("song.wav");

        fixture(
            "videotestsrc num-buffers=60 pattern=red ! video/x-raw,format=I420,width=128,height=96,framerate=30/1 !              x264enc tune=zerolatency ! h264parse ! mp4mux ! filesink name=output",
            &video,
        );
        fixture(
            "videotestsrc num-buffers=1 pattern=blue ! video/x-raw,width=128,height=96 !              pngenc ! filesink name=output",
            &image,
        );
        fixture(
            "audiotestsrc num-buffers=12 ! wavenc ! filesink name=output",
            &audio,
        );

        let clips = || {
            vec![
                ClipInfo {
                    uri: uri(&video),
                    scaled_width: 128,
                    output_width: 112,
                    start_ms: 200,
                    end_ms: 600,
                    overlay: Some(TextOverlay {
                        text: "Clip".to_string(),
                        font_size: 18,
                    }),
                    is_image: false,
                },
                ClipInfo {
                    uri: uri(&image),
                    scaled_width: 128,
                    output_width: 128,
                    start_ms: 0,
                    end_ms: 0,
                    overlay: Some(TextOverlay {
                        text: "2".to_string(),
                        font_size: 36,
                    }),
                    is_image: true,
                },
            ]
        };
        let run = |mode| {
            render(RenderParams {
                clips: clips(),
                mode,
                width: 162,
                height: 96,
                duration_secs: 5,
                audio: Some(audio.clone()),
                easing: ScrollEasing::Ease,
                progress: Arc::new(AtomicU64::new(0)),
                cancel: CancellationToken::new(),
            })
            .unwrap()
        };

        let path = directory.path().join("render.mp4");
        run(RenderMode::Export {
            path: path.clone(),
            encoding: ExportEncoding::new(Codec::X264, Quality::Medium, Effort::Medium, false),
        });
        let cancel = CancellationToken::new();
        let rendered_clip = ClipInfo {
            uri: uri(&path),
            scaled_width: 162,
            output_width: 162,
            start_ms: 0,
            end_ms: 5000,
            overlay: None,
            is_image: false,
        };
        let mut decoder = VideoDecoder::new(&rendered_clip, 96, &cancel).unwrap();
        let initial = decoder
            .frame(0, &cancel)
            .unwrap()
            .map_readable()
            .unwrap()
            .as_slice()[80 * 4..80 * 4 + 3]
            .to_vec();
        let later = decoder
            .frame(4_800_000_000, &cancel)
            .unwrap()
            .map_readable()
            .unwrap()
            .as_slice()[80 * 4..80 * 4 + 3]
            .to_vec();
        assert_ne!(
            initial, later,
            "scroll must reveal the blue image at the right"
        );
        let music = AudioDecoder::new(&uri(&path))
            .unwrap()
            .read(1600, &cancel)
            .unwrap();
        assert!(music.iter().any(|&byte| byte != 0));

        run(RenderMode::Preview(directory.path().to_path_buf()));
        let playlist = fs::read_to_string(directory.path().join("index.m3u8")).unwrap();
        assert!(playlist.starts_with("#EXTM3U") && playlist.contains("#EXT-X-ENDLIST"));
        let segments: Vec<_> = playlist
            .lines()
            .filter(|line| line.ends_with(".ts"))
            .collect();
        assert!(segments.len() >= 4, "{playlist}");
        assert_eq!(segments[0], "segment00000.ts");
        assert!(
            segments
                .iter()
                .all(|segment| directory.path().join(segment).is_file())
        );
    }

    #[test]
    fn optional_software_codecs_create_mp4() {
        gst::init().unwrap();
        let directory = tempfile::tempdir().unwrap();
        for (factory, codec) in [("x265enc", Codec::Hevc), ("svtav1enc", Codec::Av1)] {
            if gst::ElementFactory::find(factory).is_none() {
                continue;
            }
            let path = directory.path().join(format!("{factory}.mp4"));
            let mode = RenderMode::Export {
                path: path.clone(),
                encoding: ExportEncoding::new(codec, Quality::Medium, Effort::Low, false),
            };
            let output = Output::new(160, 96, &mode, false).unwrap();
            let cancel = CancellationToken::new();
            for index in 0..FPS {
                output
                    .push(
                        &output.video,
                        vec![0; 160 * 96 * 4],
                        frame_time(index),
                        frame_time(index + 1) - frame_time(index),
                        &cancel,
                    )
                    .unwrap();
            }
            output.finish(&cancel).unwrap();
            assert!(std::fs::metadata(path).unwrap().len() > 0);
        }
    }
}
