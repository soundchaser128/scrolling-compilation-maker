import type {
  ClipPage,
  ClipSearch,
  CompilationRequest,
  ProjectDetails,
  ProjectSummary,
  RenderStatus,
} from "./types";

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

async function request(path: string, init?: RequestInit, fetcher = fetch): Promise<Response> {
  const res = await fetcher(path, {
    headers: { "content-type": "application/json" },
    ...init,
  });
  if (!res.ok) {
    const body = await res.json().catch(() => null);
    throw new ApiError(
      res.status,
      body?.error ?? (res.statusText || `Request failed (${res.status})`),
    );
  }
  return res;
}

async function req<T>(path: string, init?: RequestInit, fetcher = fetch): Promise<T> {
  return (await request(path, init, fetcher)).json() as Promise<T>;
}

const projectPath = (id: string) => `/api/projects/${encodeURIComponent(id)}`;

export const api = {
  projects: () => req<ProjectSummary[]>("/api/projects"),
  createProject: (name: string, description: string | null) =>
    req<{ id: string }>("/api/projects", {
      method: "POST",
      body: JSON.stringify({ name, description }),
    }),
  project: (id: string, fetcher = fetch) =>
    req<ProjectDetails>(projectPath(id), undefined, fetcher),
  saveProject: (id: string, revision: number, body: string) =>
    req<{ rev: number }>(`${projectPath(id)}?rev=${revision}`, { method: "PUT", body }),
  deleteProject: (id: string, revision: number) =>
    request(`${projectPath(id)}?rev=${revision}`, { method: "DELETE" }),
  tags: (q: string) => req<string[]>(`/api/tags?query=${encodeURIComponent(q)}`),
  people: (q: string) => req<string[]>(`/api/people?query=${encodeURIComponent(q)}`),
  clips: ({ query, ...filters }: ClipSearch, page: number, signal: AbortSignal) => {
    const params = new URLSearchParams({ page: String(page) });
    if (query) params.set("query", query);
    return req<ClipPage>(`/api/clips?${params}`, {
      method: "POST",
      body: JSON.stringify(filters),
      signal,
    });
  },
  render: (projectId: string, revision: number) =>
    req<{ id: string; rev: number }>(`${projectPath(projectId)}/render?rev=${revision}`, {
      method: "POST",
    }),
  preview: (projectId: string, body: CompilationRequest) =>
    req<{ id: string }>(`${projectPath(projectId)}/preview`, {
      method: "POST",
      body: JSON.stringify(body),
    }),
  previewStatus: (id: string, signal: AbortSignal) =>
    req<RenderStatus>(`/api/preview/${id}`, { signal }),
  cancelPreview: (id: string) => fetch(`/api/preview/${id}`, { method: "DELETE", keepalive: true }),
  status: (id: string) => req<RenderStatus>(`/api/render/${id}`),
  outputUrl: (id: string) => `/api/output/${id}`,
  summaryUrl: (id: string) => `/api/summary/${id}`,
};
