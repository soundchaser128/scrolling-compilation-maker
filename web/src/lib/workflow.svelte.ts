import { SvelteMap } from "svelte/reactivity";
import type { ClipCandidate, ClipPagination, ClipSearch, CompilationRequest } from "#lib/types.js";
import {
  clipWidth,
  defaultTiming,
  estimateVisibility,
  excerptRange,
  type TimingSettings,
} from "./timing.js";

interface WorkflowData {
  clips: ClipCandidate[] | null;
  retainedClips: ClipCandidate[];
  search: ClipSearch | null;
  clipPagination: ClipPagination | null;
  selected: string[];
  ranges: Record<string, [number, number]>;
  jobId: string | null;
  timing: TimingSettings;
  overlay: "none" | "performers" | "tags";
  song: string;
}

const empty = (): WorkflowData => ({
  clips: null,
  retainedClips: [],
  search: null,
  clipPagination: null,
  selected: [],
  ranges: {},
  jobId: null,
  timing: { ...defaultTiming },
  overlay: "none",
  song: "",
});

function restore(): WorkflowData {
  try {
    const saved = sessionStorage.getItem("workflow");
    if (!saved) return empty();
    const { version, ...data } = JSON.parse(saved) as Partial<WorkflowData> & { version?: number };
    const restored = { ...empty(), ...data, timing: { ...defaultTiming, ...data.timing } };
    if (version === undefined) {
      // Earlier versions rendered in result order, regardless of the order clips were picked.
      const selected = new Set(restored.selected);
      restored.selected = (restored.clips ?? [])
        .filter((clip) => selected.has(clip.id))
        .map((clip) => clip.id);
    }
    return restored;
  } catch {
    return empty();
  }
}

export const workflow = $state<WorkflowData>(restore());

export function saveWorkflow() {
  try {
    sessionStorage.setItem("workflow", JSON.stringify({ ...workflow, version: 1 }));
  } catch {
    // The workflow still works for the current page session if storage is unavailable.
  }
}

export function selectedClips(): ClipCandidate[] {
  const clipsById = new SvelteMap(
    [...(workflow.clips ?? []), ...workflow.retainedClips].map((clip) => [clip.id, clip]),
  );
  return workflow.selected.flatMap((id) => {
    const clip = clipsById.get(id);
    return clip ? [clip] : [];
  });
}

export function compilationIssue(clips: ClipCandidate[], timing: TimingSettings): string | null {
  if (clips.length < 2) return "Select at least two clips.";
  if (
    !Number.isInteger(timing.duration_secs) ||
    timing.duration_secs < 1 ||
    timing.duration_secs > 120
  )
    return "Set a duration between 1 and 120 seconds in output settings.";
  if (clips.reduce((sum, clip) => sum + clipWidth(clip, timing), 0) <= timing.viewport_width)
    return "Add more clips or choose a narrower output aspect ratio to make room for scrolling.";
  return null;
}

export function compilationRequest(): CompilationRequest {
  const { timing, song, overlay, ranges } = workflow;
  const chosen = selectedClips();
  const visibility = estimateVisibility(chosen, timing);

  return {
    ...timing,
    crop: timing.crop || null,
    song: song.trim() || null,
    text: overlay === "none" ? null : overlay,
    clips: chosen.map((clip) => {
      const [start_ms, end_ms] = excerptRange(clip, ranges[clip.id]?.[0] ?? 0, visibility[clip.id]);
      const {
        id,
        content_url,
        title,
        alexandria_url,
        file_type,
        mime_type,
        width,
        height,
        performers,
        tags,
      } = clip;
      return {
        id,
        content_url,
        title,
        alexandria_url,
        file_type,
        mime_type,
        width,
        height,
        start_ms,
        end_ms,
        performers,
        tags,
      };
    }),
  };
}
