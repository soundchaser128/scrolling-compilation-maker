import type { ClipCandidate, Easing } from "./types.js";

export interface TimingSettings {
  durationSecs: number | null | undefined;
  viewportWidth: number;
  viewportHeight: number;
  easing: Easing;
  crop: string;
}

export const defaultTiming: TimingSettings = {
  durationSecs: 60,
  viewportWidth: 1920,
  viewportHeight: 1080,
  easing: "linear",
  crop: "",
};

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

export function clampClipStart(clip: ClipCandidate, startMs: number): number {
  return Math.max(0, Math.min(Math.round(startMs), clip.durationMs - 1));
}
