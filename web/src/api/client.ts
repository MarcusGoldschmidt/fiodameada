import type {
  ArtifactView,
  CaseStatusView,
  CaseView,
  EvidenceDetailView,
  EvidenceSearchHitView,
  EvidenceView,
  JobView,
  PaginatedResponse,
  SourceView,
} from "./types";

let cachedApiBase: string | null = null;

async function apiBase(): Promise<string> {
  if (cachedApiBase !== null) return cachedApiBase;

  const envBase = import.meta.env.VITE_API_URL;
  if (envBase) {
    cachedApiBase = envBase;
    return envBase;
  }

  if ("__TAURI_INTERNALS__" in window) {
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      const port = await invoke<number>("api_port");
      cachedApiBase = `http://127.0.0.1:${port}`;
      return cachedApiBase;
    } catch {
      // fall through to same-origin
    }
  }

  cachedApiBase = "";
  return cachedApiBase;
}

class ApiError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function request<T>(path: string): Promise<T> {
  const base = await apiBase();
  const response = await fetch(`${base}${path}`);
  if (!response.ok) {
    let message = response.statusText;
    try {
      const body = (await response.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      // ignore
    }
    throw new ApiError(response.status, message);
  }
  return (await response.json()) as T;
}

async function requestRaw(path: string): Promise<Response> {
  const base = await apiBase();
  const response = await fetch(`${base}${path}`);
  if (!response.ok) {
    let message = response.statusText;
    try {
      const body = (await response.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      // ignore
    }
    throw new ApiError(response.status, message);
  }
  return response;
}

export function evidenceContentUrl(evidenceId: string, download = false): string {
  const params = download ? "?download=1" : "";
  return `/api/v1/evidences/${encodeURIComponent(evidenceId)}/content${params}`;
}

export async function resolveApiUrl(path: string): Promise<string> {
  const base = await apiBase();
  return `${base}${path}`;
}

export const api = {
  listCases: () => request<CaseView[]>("/api/v1/cases"),
  getCase: (id: string) => request<CaseView>(`/api/v1/cases/${encodeURIComponent(id)}`),
  getCaseStatus: (id: string) =>
    request<CaseStatusView>(`/api/v1/cases/${encodeURIComponent(id)}/status`),
  listSources: (caseId: string) =>
    request<SourceView[]>(`/api/v1/sources?case_id=${encodeURIComponent(caseId)}`),
  getSource: (sourceId: string) =>
    request<SourceView>(`/api/v1/sources/${encodeURIComponent(sourceId)}`),
  listEvidencesBySource: (sourceId: string) =>
    request<EvidenceView[]>(
      `/api/v1/evidences?source_id=${encodeURIComponent(sourceId)}`,
    ),
  listRootEvidencesBySource: (
    sourceId: string,
    pagination: { limit: number; offset: number },
  ) => {
    const params = new URLSearchParams({
      source_id: sourceId,
      roots_only: "true",
      limit: String(pagination.limit),
      offset: String(pagination.offset),
    });
    return request<PaginatedResponse<EvidenceView>>(`/api/v1/evidences?${params.toString()}`);
  },
  listEvidencesByParent: (parentId: string) =>
    request<EvidenceView[]>(
      `/api/v1/evidences?parent_evidence_id=${encodeURIComponent(parentId)}`,
    ),
  getEvidence: (id: string) =>
    request<EvidenceDetailView>(`/api/v1/evidences/${encodeURIComponent(id)}`),
  fetchEvidenceContent: async (id: string) => {
    const response = await requestRaw(evidenceContentUrl(id));
    return response.text();
  },
  getArtifact: (id: string) =>
    request<ArtifactView>(`/api/v1/artifacts/${encodeURIComponent(id)}`),
  listJobs: (
    caseId: string,
    filters?: { status?: string; topic?: string },
  ) => {
    const params = new URLSearchParams({ case_id: caseId });
    if (filters?.status) params.set("status", filters.status);
    if (filters?.topic) params.set("topic", filters.topic);
    return request<JobView[]>(`/api/v1/jobs?${params.toString()}`);
  },
  searchEvidences: (
    caseId: string,
    q: string,
    pagination: { limit: number; offset: number },
  ) => {
    const params = new URLSearchParams({
      case_id: caseId,
      q,
      limit: String(pagination.limit),
      offset: String(pagination.offset),
    });
    return request<PaginatedResponse<EvidenceSearchHitView>>(
      `/api/v1/search?${params.toString()}`,
    );
  },
};

export { ApiError };
