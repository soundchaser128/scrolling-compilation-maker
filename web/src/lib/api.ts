import type {
  ClipPage,
  ClipSearch,
  CompilationRequest,
  RenderRequest,
  RenderStatus,
} from "./types";

async function req<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    headers: { "content-type": "application/json" },
    ...init,
  });
  if (!res.ok) {
    const body = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error(body.error ?? res.statusText);
  }
  return res.json() as Promise<T>;
}

export const api = {
  tags: (q: string) => req<string[]>(`/api/tags?query=${encodeURIComponent(q)}`),
  people: (q: string) => req<string[]>(`/api/people?query=${encodeURIComponent(q)}`),
  clips: ({ query, ...filters }: ClipSearch, page: number) => {
    const params = new URLSearchParams({ page: String(page) });
    if (query) params.set("query", query);
    return req<ClipPage>(`/api/clips?${params}`, {
      method: "POST",
      body: JSON.stringify(filters),
    });
  },
  render: (body: RenderRequest) =>
    req<{ id: string }>("/api/render", { method: "POST", body: JSON.stringify(body) }),
  preview: (body: CompilationRequest) =>
    req<{ id: string }>("/api/preview", { method: "POST", body: JSON.stringify(body) }),
  previewStatus: (id: string, signal: AbortSignal) =>
    req<RenderStatus>(`/api/preview/${id}`, { signal }),
  cancelPreview: (id: string) => fetch(`/api/preview/${id}`, { method: "DELETE", keepalive: true }),
  status: (id: string) => req<RenderStatus>(`/api/render/${id}`),
  outputUrl: (id: string) => `/api/output/${id}`,
  summaryUrl: (id: string) => `/api/summary/${id}`,
};
