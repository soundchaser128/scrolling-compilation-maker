import type { ClipCandidate, Easing } from "./types.js";

export interface TimingSettings {
  durationSecs: number;
  viewportWidth: number;
  viewportHeight: number;
  easing: Easing;
  crop: string;
}

export const defaultTiming: TimingSettings = {
  durationSecs: 60,
  viewportWidth: 1080,
  viewportHeight: 1920,
  easing: "linear",
  crop: "",
};

export interface Visibility {
  enter: number;
  exit: number;
  duration: number;
}

// Match the integer scaling and even-pixel rounding in the renderer.
export function clipWidth(clip: ClipCandidate, settings: TimingSettings): number {
  let width =
    clip.height > 0
      ? Math.floor((clip.width * settings.viewportHeight) / clip.height)
      : settings.viewportWidth;
  width += width % 2;
  const match = /^(\d+):(\d+)$/.exec(settings.crop.trim());
  if (match && +match[1] > 0 && +match[2] > 0) {
    let crop = Math.floor((settings.viewportHeight * +match[1]) / +match[2]);
    crop += crop % 2;
    width = Math.min(width, crop);
  }
  return width;
}

export function scrollProgress(time: number, easing: Easing): number {
  return easing === "linear" ? time : 0.3 * time + 0.7 * time * time * (3 - 2 * time);
}

export function timeAtOffset(fraction: number, easing: Easing): number {
  const target = Math.max(0, Math.min(1, fraction));
  if (easing === "linear") return target;
  let low = 0,
    high = 1;
  for (let i = 0; i < 50; i++) {
    const mid = (low + high) / 2;
    if (scrollProgress(mid, easing) < target) low = mid;
    else high = mid;
  }
  return (low + high) / 2;
}

// Visibility includes partial entrance/exit and is clipped to the output duration.
export function estimateVisibility(
  clips: ClipCandidate[],
  settings: TimingSettings,
): Record<string, Visibility> {
  const widths = clips.map((clip) => clipWidth(clip, settings));
  const distance = widths.reduce((sum, width) => sum + width, 0) - settings.viewportWidth;
  if (distance <= 0 || !(settings.durationSecs > 0)) return {};
  let left = 0;
  return Object.fromEntries(
    clips.map((clip, i) => {
      const enter =
        timeAtOffset((left - settings.viewportWidth) / distance, settings.easing) *
        settings.durationSecs;
      left += widths[i];
      const exit = timeAtOffset(left / distance, settings.easing) * settings.durationSecs;
      return [clip.id, { enter, exit, duration: exit - enter }];
    }),
  );
}

export function excerptRange(
  clip: ClipCandidate,
  start: number,
  visibility?: Visibility,
): [number, number] {
  const safeStart = Math.max(0, Math.min(Math.round(start), Math.max(0, clip.duration_ms - 1)));
  return [
    safeStart,
    Math.min(
      clip.duration_ms,
      safeStart + Math.max(1, Math.ceil((visibility?.duration ?? clip.duration_ms / 1000) * 1000)),
    ),
  ];
}
