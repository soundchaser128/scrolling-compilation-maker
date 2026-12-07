use std::time::{Duration, Instant};

use color_eyre::eyre::{OptionExt, Result, bail, ensure, eyre};
use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app::AppSink;
use tokio_util::sync::CancellationToken;

use super::{ActiveElement, check_bus, element};
use crate::types::{ClipInfo, TextOverlay};

pub const AUDIO_RATE: u32 = 48_000;
pub const AUDIO_FRAME_BYTES: usize = 8;

struct Decoder {
    pipeline: ActiveElement,
    sink: AppSink,
    bus: gst::Bus,
}

impl Decoder {
    fn new(uri: &str, media: &str, chain: &str, overlay: Option<&TextOverlay>) -> Result<Self> {
        let bin = gst::parse::bin_from_description(chain, false)?;
        // textoverlay also has an unlinked subtitle pad. Ghost the media
        // input explicitly so the decoder sees a raw video sink.
        let input = bin
            .by_name("input")
            .and_then(|input| input.static_pad("sink"))
            .ok_or_eyre("Decoder bin has no media input")?;
        bin.add_pad(
            &gst::GhostPad::builder_with_target(&input)?
                .name("sink")
                .build(),
        )?;
        if let Some(overlay) = overlay {
            let element = bin
                .by_name("overlay")
                .ok_or_eyre("Text overlay is unavailable")?;
            element.set_property("text", overlay.text.as_str());
            element.set_property("auto-resize", false);
            element.set_property("font-desc", format!("Sans {}", overlay.font_size));
        }
        let sink = bin
            .by_name("samples")
            .and_then(|sink| sink.downcast::<AppSink>().ok())
            .ok_or_eyre("Decoder appsink is unavailable")?;

        let player = element("playbin")?;
        player.set_property("uri", uri);
        player.set_property_from_str("flags", media);
        player.set_property(&format!("{media}-sink"), &bin);
        let bus = player.bus().ok_or_eyre("Decoder bus is unavailable")?;
        Ok(Self {
            pipeline: ActiveElement(player),
            sink,
            bus,
        })
    }

    fn set_state(&self, state: gst::State) -> Result<()> {
        self.pipeline.0.set_state(state)?;
        Ok(())
    }

    fn pull(&self, preroll: bool, cancel: &CancellationToken) -> Result<Option<gst::Sample>> {
        let deadline = Instant::now() + Duration::from_secs(30);
        let timeout = gst::ClockTime::from_mseconds(100);
        loop {
            ensure!(!cancel.is_cancelled(), "Render canceled");
            check_bus(&self.bus)?;
            let sample = if preroll {
                self.sink.try_pull_preroll(timeout)
            } else {
                self.sink.try_pull_sample(timeout)
            };
            if sample.is_some() {
                return Ok(sample);
            }
            check_bus(&self.bus)?;
            if self.sink.is_eos() {
                return Ok(None);
            }
            ensure!(
                Instant::now() < deadline,
                "Timed out waiting for decoded media"
            );
        }
    }

    fn seek(&self, position: gst::ClockTime) -> Result<()> {
        self.pipeline
            .0
            .seek_simple(gst::SeekFlags::FLUSH | gst::SeekFlags::ACCURATE, position)?;
        Ok(())
    }
}

pub struct VideoDecoder {
    decoder: Decoder,
    current: Option<gst::Buffer>,
    next: Option<gst::Buffer>,
    start: gst::ClockTime,
    length: u64,
    loop_index: u64,
    image: bool,
    exhausted: bool,
}

impl VideoDecoder {
    pub fn new(clip: &ClipInfo, height: u32, cancel: &CancellationToken) -> Result<Self> {
        let crop = clip.scaled_width - clip.output_width;
        let overlay = if clip.overlay.is_some() {
            "textoverlay name=overlay halignment=center valignment=bottom ypad=20 draw-outline=true draw-shadow=false !"
        } else {
            ""
        };
        let chain = format!(
            "videoconvert name=input ! videoscale add-borders=false !              video/x-raw,format=RGBA,width={},height={height},pixel-aspect-ratio=1/1 !              videocrop left={} right={} ! {overlay}              videoconvert ! video/x-raw,format=RGBA !              appsink name=samples sync=false max-buffers=2 enable-last-sample=false",
            clip.scaled_width,
            crop / 2,
            crop - crop / 2
        );
        let decoder = Decoder::new(&clip.uri, "video", &chain, clip.overlay.as_ref())?;
        decoder.set_state(gst::State::Paused)?;
        let first = decoder
            .pull(true, cancel)?
            .ok_or_eyre("Clip has no video frames")?;
        let start = gst::ClockTime::from_mseconds(if clip.is_image { 0 } else { clip.start_ms });
        let mut length = 1;
        if !clip.is_image {
            let end = gst::ClockTime::from_mseconds(clip.end_ms);
            let end = decoder
                .pipeline
                .0
                .query_duration::<gst::ClockTime>()
                .map_or(end, |duration| duration.min(end));
            ensure!(end > start, "Clip range starts after the end of the video");
            length = (end - start).nseconds();
            if start != gst::ClockTime::ZERO {
                decoder
                    .seek(start)
                    .map_err(|error| eyre!("Could not seek to clip start: {error}"))?;
            }
            decoder.set_state(gst::State::Playing)?;
        }
        Ok(Self {
            decoder,
            current: clip.is_image.then(|| first.buffer_owned()).flatten(),
            next: None,
            start,
            length,
            loop_index: 0,
            image: clip.is_image,
            exhausted: false,
        })
    }

    pub fn frame(&mut self, elapsed_ns: u64, cancel: &CancellationToken) -> Result<&gst::Buffer> {
        if self.image {
            return self.current.as_ref().ok_or_eyre("Image has no frame");
        }
        let loop_index = elapsed_ns / self.length;
        if loop_index != self.loop_index {
            self.decoder.seek(self.start)?;
            self.loop_index = loop_index;
            self.current = None;
            self.next = None;
            self.exhausted = false;
        }
        let target = self.start + gst::ClockTime::from_nseconds(elapsed_ns % self.length);
        loop {
            if self.next.is_none() && !self.exhausted {
                self.next = self
                    .decoder
                    .pull(false, cancel)?
                    .and_then(|sample| sample.buffer_owned());
                self.exhausted = self.next.is_none();
            }
            let Some(next) = &self.next else { break };
            if self.current.is_some() && next.pts().is_some_and(|pts| pts > target) {
                break;
            }
            self.current = self.next.take();
        }
        self.current
            .as_ref()
            .ok_or_eyre("Clip range has no video frames")
    }
}

pub struct AudioDecoder {
    decoder: Decoder,
    pending: Vec<u8>,
    consumed: usize,
}

impl AudioDecoder {
    pub fn new(uri: &str) -> Result<Self> {
        let chain = format!(
            "audioconvert name=input ! audioresample !              audio/x-raw,format=F32LE,channels=2,rate={AUDIO_RATE},layout=interleaved !              appsink name=samples sync=false max-buffers=2 enable-last-sample=false"
        );
        let decoder = Decoder::new(uri, "audio", &chain, None)?;
        decoder.set_state(gst::State::Playing)?;
        Ok(Self {
            decoder,
            pending: Vec::new(),
            consumed: 0,
        })
    }

    pub fn read(&mut self, samples: usize, cancel: &CancellationToken) -> Result<Vec<u8>> {
        let size = samples * AUDIO_FRAME_BYTES;
        let mut bytes = Vec::with_capacity(size);
        let mut restarted = false;
        while bytes.len() < size {
            if self.consumed == self.pending.len() {
                let Some(sample) = self.decoder.pull(false, cancel)? else {
                    if restarted {
                        bail!("Song has no decodable audio");
                    }
                    self.decoder.seek(gst::ClockTime::ZERO)?;
                    restarted = true;
                    continue;
                };
                let buffer = sample.buffer().ok_or_eyre("Song sample has no buffer")?;
                self.pending = buffer.map_readable()?.as_slice().to_vec();
                self.consumed = 0;
                if !self.pending.is_empty() {
                    restarted = false;
                }
            }
            let count = (size - bytes.len()).min(self.pending.len() - self.consumed);
            bytes.extend_from_slice(&self.pending[self.consumed..self.consumed + count]);
            self.consumed += count;
        }
        Ok(bytes)
    }
}
