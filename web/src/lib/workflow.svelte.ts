import type { ClipCandidate, CompilationRequest } from '#lib/types.js';
import { defaultTiming, estimateVisibility, excerptRange, type TimingSettings } from './timing.js';

interface WorkflowData {
  clips: ClipCandidate[] | null;
  selected: string[];
  ranges: Record<string, [number, number]>;
  jobId: string | null;
  timing: TimingSettings;
  overlay: 'none' | 'performers' | 'tags';
  song: string;
}

const empty = (): WorkflowData => ({
  clips: null,
  selected: [],
  ranges: {},
  jobId: null,
  timing: { ...defaultTiming },
  overlay: 'none',
  song: ''
});

function restore(): WorkflowData {
  try {
    const saved = sessionStorage.getItem('workflow');
    if (!saved) return empty();
    const data = JSON.parse(saved);
    return { ...empty(), ...data, timing: { ...defaultTiming, ...data.timing } };
  } catch {
    return empty();
  }
}

export const workflow = $state<WorkflowData>(restore());

export function saveWorkflow() {
  try {
    sessionStorage.setItem('workflow', JSON.stringify(workflow));
  } catch {
    // The workflow still works for the current page session if storage is unavailable.
  }
}

export function compilationRequest(): CompilationRequest {
  const { timing, song, overlay, ranges } = workflow;
  const chosen = (workflow.clips ?? []).filter((clip) => workflow.selected.includes(clip.id));
  const visibility = estimateVisibility(chosen, timing);

  return {
    ...timing,
    crop: timing.crop || null,
    song: song.trim() || null,
    text: overlay === 'none' ? null : overlay,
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
        tags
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
        tags
      };
    })
  };
}
