export interface ClipCandidate {
  id: string;
  contentUrl: string;
  title: string | null;
  alexandriaUrl: string;
  fileType: "video" | "image";
  mimeType: string;
  width: number;
  height: number;
  durationMs: number;
  tags: string[];
  performers: string[];
  popularity: number;
}

export type Orientation = "portrait" | "landscape" | "square" | "any";
export type ClipOrder = "relevance" | "newest" | "popularity";

export interface ClipSearch {
  query: string;
  tags: string[];
  people: string[];
  orientation: Orientation;
  category: string;
  order: ClipOrder;
  withImages: boolean;
  maxDurationSeconds: number | null;
}

export interface ClipPagination {
  page: number;
  first: boolean;
  last: boolean;
  totalPages: number;
  size: number;
}

export interface ClipPage extends ClipPagination {
  content: ClipCandidate[];
}

export type Codec = "x264" | "hevc" | "av1";
export type Quality = "low" | "medium" | "high" | "veryhigh";
export type Effort = "low" | "medium" | "high";
export type Easing = "linear" | "ease";

export interface ClipSelection {
  id: string;
  contentUrl: string;
  title: string | null;
  alexandriaUrl: string;
  fileType: "video" | "image";
  mimeType: string;
  width: number;
  height: number;
  startMs: number;
  endMs: number;
  performers: string[];
  tags: string[];
}

export interface CompilationRequest {
  clips: ClipSelection[];
  viewportWidth: number;
  viewportHeight: number;
  durationSecs: number;
  easing: Easing;
  text: "performers" | "tags" | "index" | null;
  crop: string | null;
  song: string | null;
}

export interface RenderRequest extends CompilationRequest {
  codec: Codec;
  quality: Quality;
  effort: Effort;
  gpu: boolean;
}

export interface RenderStatus {
  state: "queued" | "running" | "done" | "failed";
  progress: number;
  previewUrl?: string | null;
  outputPath: string | null;
  error: string | null;
}

export interface ProjectSummary {
  id: string;
  name: string;
  created_at: string;
  updated_at: string;
  revision: number;
}

export interface ProjectDetails extends ProjectSummary {
  description: string | null;
  draft_version: number;
  draft_json: string;
  render_id: string | null;
  render_error: string | null;
}
