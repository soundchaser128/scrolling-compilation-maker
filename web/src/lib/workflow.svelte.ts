import { createContext } from "svelte";
import { SvelteMap } from "svelte/reactivity";
import { api, ApiError } from "./api.js";
import type {
  ClipCandidate,
  ClipPagination,
  ClipSearch,
  CompilationRequest,
  ProjectDetails,
  RenderRequest,
} from "./types.js";
import { clampClipStart, clipWidth, defaultTiming, type TimingSettings } from "./timing.js";

interface WorkflowData {
  clips: ClipCandidate[] | null;
  retainedClips: ClipCandidate[];
  search: ClipSearch | null;
  clipPagination: ClipPagination | null;
  selected: string[];
  starts: Record<string, number>;
  timing: TimingSettings;
  overlay: "none" | "performers" | "tags";
  song: string;
  encoding: Pick<RenderRequest, "codec" | "quality" | "effort" | "gpu">;
}

const defaultEncoding = { codec: "x264", quality: "medium", effort: "medium", gpu: false } as const;

export class ProjectWorkflow {
  draft = $state<WorkflowData>({
    clips: null,
    retainedClips: [],
    search: null,
    clipPagination: null,
    selected: [],
    starts: {},
    timing: { ...defaultTiming },
    overlay: "none",
    song: "",
    encoding: { ...defaultEncoding },
  });

  revision = $state(0);
  renderId = $state<string | null>(null);
  dirty = $state(false);
  saving = $state(false);
  rendering = $state(false);
  conflict = $state(false);
  saveError = $state<string | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;
  private pending: Promise<void> | undefined;

  constructor(readonly project: ProjectDetails) {
    const draft = JSON.parse(project.draft_json) as Partial<WorkflowData>;
    // Copy known fields so only the draft contract is sent back to the server.
    Object.assign(this.draft, {
      clips: draft.clips ?? null,
      retainedClips: draft.retainedClips ?? [],
      search: draft.search ?? null,
      clipPagination: draft.clipPagination ?? null,
      selected: draft.selected ?? [],
      starts: draft.starts ?? {},
      timing: { ...defaultTiming, ...draft.timing },
      overlay: draft.overlay ?? "none",
      song: draft.song ?? "",
      encoding: { ...defaultEncoding, ...draft.encoding },
    });
    this.revision = project.revision;
    this.renderId = project.render_id;
  }

  changed() {
    this.dirty = true;
    clearTimeout(this.timer);
    if (!this.pending && !this.rendering && !this.saveError) {
      this.timer = setTimeout(() => void this.flush(), 350);
    }
  }

  async flush(): Promise<boolean> {
    clearTimeout(this.timer);
    if (this.conflict) return false;
    if (this.pending) {
      await this.pending;
      return !this.dirty;
    }
    if (!this.dirty) return true;
    this.pending = this.saveChanges();
    try {
      await this.pending;
      return !this.dirty;
    } finally {
      this.pending = undefined;
    }
  }

  private async saveChanges() {
    this.saving = true;
    this.saveError = null;
    try {
      while (this.dirty) {
        const { durationSecs } = this.draft.timing;
        const body = JSON.stringify({
          ...this.draft,
          timing: {
            ...this.draft.timing,
            durationSecs:
              durationSecs != null &&
              Number.isInteger(durationSecs) &&
              durationSecs >= 0 &&
              durationSecs <= 0xffffffff
                ? durationSecs
                : null,
          },
        });
        this.dirty = false;
        const { rev } = await api.saveProject(this.project.id, this.revision, body);
        this.revision = rev;
      }
    } catch (error) {
      this.dirty = true;
      this.reportConflict(error);
      if (!this.conflict) this.saveError = String(error);
    } finally {
      this.saving = false;
    }
  }

  private reportConflict(error: unknown) {
    if (error instanceof ApiError && error.status === 409) {
      this.conflict = true;
      this.saveError =
        "This project changed in another tab. Reload the server version to continue.";
    }
  }

  async startRender() {
    if (this.rendering) return;
    this.rendering = true;
    try {
      if (!(await this.flush())) return;
      const { id, rev } = await api.render(this.project.id, this.revision);
      this.revision = rev;
      this.renderId = id;
    } catch (error) {
      this.reportConflict(error);
      throw error;
    } finally {
      this.rendering = false;
      if (this.dirty && !this.saveError) this.changed();
    }
  }
}

export const [getProjectWorkflow, setProjectWorkflow] = createContext<ProjectWorkflow>();

export function selectedClips(workflow: WorkflowData): ClipCandidate[] {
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
    timing.durationSecs == null ||
    !Number.isInteger(timing.durationSecs) ||
    timing.durationSecs < 1 ||
    timing.durationSecs > 120
  )
    return "Set a duration between 1 and 120 seconds in output settings.";
  if (clips.reduce((sum, clip) => sum + clipWidth(clip, timing), 0) <= timing.viewportWidth)
    return "Add more clips or choose a narrower output aspect ratio to make room for scrolling.";
  return null;
}

export function compilationRequest(workflow: WorkflowData): CompilationRequest {
  const { timing, song, overlay, starts } = workflow;
  const chosen = selectedClips(workflow);

  return {
    ...timing,
    durationSecs: timing.durationSecs ?? 0,
    crop: timing.crop || null,
    song: song.trim() || null,
    text: overlay === "none" ? null : overlay,
    clips: chosen.map((clip) => {
      const {
        id,
        contentUrl,
        title,
        alexandriaUrl,
        fileType,
        mimeType,
        width,
        height,
        performers,
        tags,
      } = clip;
      return {
        id,
        contentUrl,
        title,
        alexandriaUrl,
        fileType,
        mimeType,
        width,
        height,
        startMs: clampClipStart(clip, starts[id] ?? 0),
        endMs: clip.durationMs,
        performers,
        tags,
      };
    }),
  };
}
