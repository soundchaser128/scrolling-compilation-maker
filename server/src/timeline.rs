use crate::types::{ClipInfo, ScrollEasing};
use color_eyre::eyre::{OptionExt, Result, bail};

pub(crate) struct ScrollTimeline {
    pub viewport_width: u32,
    pub duration_secs: u32,
    pub max_offset: u32,
    pub easing: ScrollEasing,
    pub entrance_seconds: Vec<f64>,
}

impl ScrollTimeline {
    pub(crate) fn new(
        clips: &[ClipInfo],
        viewport_width: u32,
        duration_secs: u32,
        easing: ScrollEasing,
    ) -> Result<Self> {
        let total_width = clips
            .iter()
            .try_fold(0u32, |width, clip| width.checked_add(clip.output_width))
            .ok_or_eyre("Total canvas width exceeds the supported range")?;
        if total_width <= viewport_width {
            bail!(
                "Total canvas width ({total_width}) must exceed viewport width ({viewport_width}). Select more clips or a narrower viewport."
            );
        }

        let max_offset = total_width - viewport_width;
        let mut left = 0u32;
        let entrance_seconds = clips
            .iter()
            .map(|clip| {
                let entrance = time_at_offset(
                    f64::from(left) - f64::from(viewport_width),
                    max_offset,
                    duration_secs,
                    easing,
                );
                left += clip.output_width;
                entrance
            })
            .collect();

        Ok(Self {
            viewport_width,
            duration_secs,
            max_offset,
            easing,
            entrance_seconds,
        })
    }
}

/// Invert the same blended smoothstep used by the scrolling crop.
fn time_at_offset(offset: f64, max_offset: u32, duration: u32, easing: ScrollEasing) -> f64 {
    if max_offset == 0 {
        return 0.0;
    }
    let target = (offset / max_offset as f64).clamp(0.0, 1.0);
    let progress = match easing {
        ScrollEasing::Linear => target,
        ScrollEasing::Ease => {
            let (mut low, mut high) = (0.0, 1.0);
            for _ in 0..50 {
                let mid = (low + high) / 2.0;
                let value = 0.3 * mid + 0.7 * mid * mid * (3.0 - 2.0 * mid);
                if value < target {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            (low + high) / 2.0
        }
    };
    progress * duration as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entrance_time_matches_scroll_position() {
        assert_eq!(time_at_offset(-100.0, 400, 60, ScrollEasing::Linear), 0.0);
        assert_eq!(time_at_offset(200.0, 400, 60, ScrollEasing::Linear), 30.0);
        assert_eq!(time_at_offset(500.0, 400, 60, ScrollEasing::Linear), 60.0);
        for fraction in [0.1, 0.25, 0.5, 0.8] {
            let t = time_at_offset(fraction * 400.0, 400, 60, ScrollEasing::Ease) / 60.0;
            let position = 0.3 * t + 0.7 * t * t * (3.0 - 2.0 * t);
            assert!((position - fraction).abs() < 1e-10);
        }
    }
}
