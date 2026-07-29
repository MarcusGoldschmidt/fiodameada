import type {
  ArtifactView,
  CaseStatusView,
  CaseView,
  ChatMessageView,
  ChatSendRequest,
  ChatSendResponse,
  CommunityView,
  EntityDetailView,
  EntityView,
  EvidenceDetailView,
  EvidenceSearchHitView,
  EvidenceView,
  JobDetailView,
  JobView,
  LlmCallView,
  PaginatedResponse,
  RelationView,
  SourceView,
  SubgraphView,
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

async function requestPost<T>(path: string, body: unknown): Promise<T> {
  const base = await apiBase();
  const response = await fetch(`${base}${path}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    let message = response.statusText;
    try {
      const payload = (await response.json()) as { error?: string };
      if (payload.error) message = payload.error;
    } catch {
      // ignore
    }
    throw new ApiError(response.status, message);
  }
  return (await response.json()) as T;
}

async function requestDelete<T>(path: string): Promise<T> {
  const base = await apiBase();
  const response = await fetch(`${base}${path}`, { method: "DELETE" });
  if (!response.ok) {
    let message = response.statusText;
    try {
      const payload = (await response.json()) as { error?: string };
      if (payload.error) message = payload.error;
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
  listEvidencesByRoot: (rootId: string) =>
    request<EvidenceView[]>(
      `/api/v1/evidences?root_evidence_id=${encodeURIComponent(rootId)}`,
    ),
  listArtifactsByRoot: (rootId: string) =>
    request<ArtifactView[]>(
      `/api/v1/artifacts?root_evidence_id=${encodeURIComponent(rootId)}`,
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
  getJob: (id: string) =>
    request<JobDetailView>(`/api/v1/jobs/${encodeURIComponent(id)}`),
  reprocessJob: (id: string) =>
    requestPost<JobDetailView>(
      `/api/v1/jobs/${encodeURIComponent(id)}/reprocess`,
      {},
    ),
  reprocessDeadJobs: (caseId: string, topic?: string) => {
    const params = new URLSearchParams();
    if (topic) params.set("topic", topic);
    const query = params.toString();
    const suffix = query ? `?${query}` : "";
    return requestPost<{ jobs: JobView[]; count: number }>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/jobs/reprocess-dead${suffix}`,
      {},
    );
  },
  listCaseLlmCalls: (
    caseId: string,
    filters?: { job_id?: string; summary?: boolean; limit?: number },
  ) => {
    const params = new URLSearchParams();
    if (filters?.job_id) params.set("job_id", filters.job_id);
    if (filters?.summary) params.set("summary", "true");
    if (filters?.limit != null) params.set("limit", String(filters.limit));
    const query = params.toString();
    const suffix = query ? `?${query}` : "";
    return request<LlmCallView[]>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/llm-calls${suffix}`,
    );
  },
  getLlmCall: (id: string) =>
    request<LlmCallView>(`/api/v1/llm-calls/${encodeURIComponent(id)}`),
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
  listEntities: (caseId: string, entityType?: string) => {
    const params = new URLSearchParams();
    if (entityType) params.set("entity_type", entityType);
    const query = params.toString();
    const suffix = query ? `?${query}` : "";
    return request<EntityView[]>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/entities${suffix}`,
    );
  },
  listRelations: (
    caseId: string,
    filters?: { kind?: string; review_status?: string },
  ) => {
    const params = new URLSearchParams();
    if (filters?.kind) params.set("kind", filters.kind);
    if (filters?.review_status) params.set("review_status", filters.review_status);
    const query = params.toString();
    const suffix = query ? `?${query}` : "";
    return request<RelationView[]>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/relations${suffix}`,
    );
  },
  getEntityDetail: (caseId: string, entityId: string) =>
    request<EntityDetailView>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/entities/${encodeURIComponent(entityId)}`,
    ),
  getSubgraph: (caseId: string, entityId: string, depth = 2) => {
    const params = new URLSearchParams({
      entity_id: entityId,
      depth: String(depth),
    });
    return request<SubgraphView>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/graph/subgraph?${params.toString()}`,
    );
  },
  listCommunities: (caseId: string) =>
    request<CommunityView[]>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/communities`,
    ),
  listChatMessages: (caseId: string) =>
    request<ChatMessageView[]>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/chat/messages`,
    ),
  sendChatMessage: (caseId: string, body: ChatSendRequest) =>
    requestPost<ChatSendResponse>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/chat/messages`,
      body,
    ),
  clearChatMessages: (caseId: string) =>
    requestDelete<{ deleted: number }>(
      `/api/v1/cases/${encodeURIComponent(caseId)}/chat/messages`,
    ),
};

export { ApiError };
