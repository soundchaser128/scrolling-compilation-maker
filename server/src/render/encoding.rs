use color_eyre::eyre::{Result, eyre};
use gst::prelude::*;
use gstreamer as gst;
use scrolling_media::{H264Encoder, H264Settings, OutputTarget, VideoEncoding};

use super::{RenderMode, element};
use crate::types::{Codec, Effort, Quality};

#[derive(Clone, Copy)]
pub(crate) struct ExportEncoding {
    pub codec: Codec,
    pub quality: Quality,
    pub effort: Effort,
    pub gpu: bool,
}

impl ExportEncoding {
    pub fn new(codec: Codec, quality: Quality, effort: Effort, gpu: bool) -> Self {
        Self {
            codec,
            quality,
            effort,
            gpu,
        }
    }

    fn quality_index(self) -> usize {
        match self.quality {
            Quality::Low => 0,
            Quality::Medium => 1,
            Quality::High => 2,
            Quality::VeryHigh => 3,
        }
    }

    fn effort_index(self) -> usize {
        match self.effort {
            Effort::Low => 0,
            Effort::Medium => 1,
            Effort::High => 2,
        }
    }

    fn custom(self) -> Result<VideoEncoding<'static>> {
        let q = self.quality_index();
        let e = self.effort_index();
        let parser = element(match self.codec {
            Codec::X264 => "h264parse",
            Codec::Hevc => "h265parse",
            Codec::Av1 => "av1parse",
        })?;
        let (encoder, format) =
            if self.gpu && cfg!(target_os = "macos") && !matches!(self.codec, Codec::Av1) {
                let factory = if matches!(self.codec, Codec::X264) {
                    "vtenc_h264_hw"
                } else {
                    "vtenc_h265_hw"
                };
                let encoder = element(factory)?;
                encoder.set_property("quality", [0.35f64, 0.45, 0.58, 0.70][q]);
                if encoder.has_property("rate-control") {
                    encoder.set_property_from_str("rate-control", "quality");
                }
                (encoder, "NV12")
            } else if self.gpu && !cfg!(target_os = "macos") {
                let factory = match self.codec {
                    Codec::X264 => "nvh264enc",
                    Codec::Hevc => "nvh265enc",
                    Codec::Av1 => "nvav1enc",
                };
                let encoder = element(factory)?;
                encoder.set_property_from_str("preset", ["p1", "p4", "p7"][e]);
                encoder.set_property_from_str("rc-mode", "vbr");
                let quality = match self.codec {
                    Codec::X264 => [32.0f64, 26.0, 20.0, 16.0][q],
                    Codec::Hevc => [34.0f64, 28.0, 22.0, 18.0][q],
                    Codec::Av1 => [38.0f64, 32.0, 26.0, 20.0][q],
                };
                encoder.set_property("const-quality", quality);
                (encoder, "NV12")
            } else {
                let encoder = match self.codec {
                    Codec::X264 => return Err(eyre!("H.264 uses the shared x264 encoder")),
                    Codec::Hevc => {
                        let encoder = element("x265enc")?;
                        encoder.set_property_from_str(
                            "speed-preset",
                            ["ultrafast", "medium", "veryslow"][e],
                        );
                        encoder
                            .set_property("option-string", format!("crf={}", [32, 28, 23, 18][q]));
                        encoder
                    }
                    Codec::Av1 => {
                        let encoder = element("svtav1enc")?;
                        encoder.set_property("crf", [38i32, 32, 26, 20][q]);
                        encoder.set_property("preset", [10u32, 6, 2][if self.gpu { 1 } else { e }]);
                        encoder
                    }
                };
                (encoder, "I420")
            };
        Ok(VideoEncoding {
            encoder,
            format,
            parser,
        })
    }
}

pub(super) fn attach(
    pipeline: &gst::Pipeline,
    video: &gst::Pad,
    audio: Option<&gst::Pad>,
    mode: &RenderMode,
) -> Result<()> {
    match mode {
        RenderMode::Preview(directory) => scrolling_media::attach_output(
            pipeline,
            video,
            audio,
            H264Settings {
                encoder: H264Encoder::X264 {
                    speed_preset: "ultrafast",
                    bitrate_kbps: 1800,
                },
                keyframe_interval: super::FPS,
            },
            OutputTarget::Hls {
                directory,
                target_duration_secs: 1,
                playlist_length: 0,
                max_files: 0,
                program_date_time: false,
            },
        ),
        RenderMode::Export { path, encoding }
            if matches!(encoding.codec, Codec::X264) && !encoding.gpu =>
        {
            scrolling_media::attach_output(
                pipeline,
                video,
                audio,
                H264Settings {
                    encoder: H264Encoder::X264Quality {
                        speed_preset: ["ultrafast", "medium", "veryslow"][encoding.effort_index()],
                        crf: [28, 23, 18, 14][encoding.quality_index()],
                    },
                    keyframe_interval: 250,
                },
                OutputTarget::Mp4 { path },
            )
        }
        RenderMode::Export { path, encoding } => scrolling_media::attach_encoded_output(
            pipeline,
            video,
            audio,
            encoding.custom()?,
            OutputTarget::Mp4 { path },
        ),
    }
    .map_err(|error| eyre!("{error}"))
}
