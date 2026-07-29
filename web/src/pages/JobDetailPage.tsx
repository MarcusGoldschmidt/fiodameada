import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, JobDetailView, LlmCallView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { JsonBlock } from "../components/JsonBlock";
import { JobEventsTimeline } from "../components/jobs/JobEventsTimeline";
import { LlmCallsList } from "../components/llm/LlmCallsList";
import { StatusBadge } from "../components/StatusBadge";
import { topicLabel } from "../components/pipeline/format";

const POLL_INTERVAL_MS = 2000;

function formatTimestamp(iso: string | null | undefined): string {
  if (iso) return new Date(iso).toLocaleString();
  return "—";
}

function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return "—";
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

function payloadEvidenceId(payload: unknown): string | null {
  if (payload == null || typeof payload !== "object") return null;
  const value = (payload as Record<string, unknown>).evidence_id;
  return typeof value === "string" ? value : null;
}

function isActiveStatus(status: string): boolean {
  return status === "Queued" || status === "Running" || status === "Retrying";
}

export function JobDetailPage() {
  const { jobId } = useParams();
  const [detail, setDetail] = useState<JobDetailView | null>(null);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [llmCalls, setLlmCalls] = useState<LlmCallView[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [reprocessing, setReprocessing] = useState(false);
  const [reprocessError, setReprocessError] = useState<string | null>(null);

  const shouldPollLlm =
    detail?.status === "Running" || detail?.status === "Retrying";
  const shouldPollDetail = detail != null && isActiveStatus(String(detail.status));

  useEffect(() => {
    if (!jobId) return;
    api
      .getJob(jobId)
      .then(async (jobData) => {
        setDetail(jobData);
        const caseData = await api.getCase(jobData.case_id);
        setCaseView(caseData);
      })
      .catch((err) => setError(err instanceof Error ? err.message : "failed"))
      .finally(() => setLoading(false));
  }, [jobId]);

  useEffect(() => {
    if (!jobId || !shouldPollDetail) return;

    let cancelled = false;

    const refresh = () => {
      api
        .getJob(jobId)
        .then((jobData) => {
          if (!cancelled) setDetail(jobData);
        })
        .catch(() => {});
    };

    const interval = window.setInterval(refresh, POLL_INTERVAL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [jobId, shouldPollDetail]);

  useEffect(() => {
    if (!detail) return;

    let cancelled = false;

    const loadCalls = () => {
      api
        .listCaseLlmCalls(detail.case_id, {
          job_id: detail.id,
          summary: true,
        })
        .then((calls) => {
          if (!cancelled) setLlmCalls(calls);
        })
        .catch(() => {
          if (!cancelled) setLlmCalls([]);
        });
    };

    loadCalls();

    if (!shouldPollLlm) return () => {
      cancelled = true;
    };

    const interval = window.setInterval(loadCalls, POLL_INTERVAL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [detail?.id, detail?.case_id, shouldPollLlm]);

  async function handleReprocess() {
    if (!jobId) return;
    setReprocessError(null);
    setReprocessing(true);
    try {
      const updated = await api.reprocessJob(jobId);
      setDetail(updated);
    } catch (err) {
      setReprocessError(
        err instanceof Error ? err.message : "reprocess failed",
      );
    } finally {
      setReprocessing(false);
    }
  }

  if (!jobId) return null;
  if (loading) return <p className="text-slate-400">Loading job…</p>;
  if (error) return <p className="text-red-400">{error}</p>;
  if (!detail) return null;

  const evidenceId = payloadEvidenceId(detail.payload);

  return (
    <div className="space-y-6">
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          {
            label: caseView?.name ?? detail.case_id,
            to: `/cases/${encodeURIComponent(detail.case_id)}`,
          },
          {
            label: "Jobs",
            to: `/cases/${encodeURIComponent(detail.case_id)}/jobs`,
          },
          { label: topicLabel(detail.topic) },
        ]}
      />

      <div className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-semibold">{topicLabel(detail.topic)}</h1>
        <StatusBadge value={String(detail.status)} />
        {detail.status === "Dead" && (
          <button
            type="button"
            onClick={() => void handleReprocess()}
            disabled={reprocessing}
            className="rounded-lg border border-orange-500/40 px-3 py-1 text-sm text-orange-300 transition hover:bg-orange-500/10 disabled:opacity-40"
          >
            {reprocessing ? "Reprocessing…" : "Reprocess"}
          </button>
        )}
      </div>

      {reprocessError && (
        <p className="text-sm text-red-400">{reprocessError}</p>
      )}

      <p className="font-mono text-sm text-slate-400">{detail.id}</p>

      {detail.last_error && (
        <div className="rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-3 text-sm text-red-300">
          {detail.last_error}
        </div>
      )}

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <h2 className="mb-4 text-sm font-medium uppercase tracking-wide text-slate-500">
          Summary
        </h2>
        <dl className="grid gap-3 text-sm sm:grid-cols-2 lg:grid-cols-3">
          <div>
            <dt className="text-slate-500">Kind</dt>
            <dd className="font-mono text-slate-200">{detail.kind}</dd>
          </div>
          <div>
            <dt className="text-slate-500">Topic</dt>
            <dd className="text-slate-200">{detail.topic}</dd>
          </div>
          <div>
            <dt className="text-slate-500">Attempts</dt>
            <dd className="tabular-nums text-slate-200">
              {detail.attempts}/{detail.max_attempts}
            </dd>
          </div>
          <div>
            <dt className="text-slate-500">Worker</dt>
            <dd className="font-mono text-slate-200">
              {detail.worker_id ?? "—"}
            </dd>
          </div>
          <div>
            <dt className="text-slate-500">Duration</dt>
            <dd className="tabular-nums text-slate-200">
              {formatDuration(detail.duration_ms)}
            </dd>
          </div>
          <div>
            <dt className="text-slate-500">Created</dt>
            <dd className="text-slate-200">
              {formatTimestamp(detail.created_at)}
            </dd>
          </div>
          <div>
            <dt className="text-slate-500">Started</dt>
            <dd className="text-slate-200">
              {formatTimestamp(detail.started_at)}
            </dd>
          </div>
          <div>
            <dt className="text-slate-500">Updated</dt>
            <dd className="text-slate-200">
              {formatTimestamp(detail.updated_at)}
            </dd>
          </div>
          <div>
            <dt className="text-slate-500">Leased until</dt>
            <dd className="text-slate-200">
              {formatTimestamp(detail.leased_until)}
            </dd>
          </div>
        </dl>
      </section>

      <section>
        <h2 className="mb-3 text-sm font-medium uppercase tracking-wide text-slate-500">
          Payload
        </h2>
        {evidenceId && (
          <p className="mb-2 text-sm text-slate-400">
            Evidence{" "}
            <Link
              to={`/evidences/${encodeURIComponent(evidenceId)}`}
              className="font-mono text-cyan-300 hover:underline"
            >
              {evidenceId}
            </Link>
          </p>
        )}
        <JsonBlock value={detail.payload} />
      </section>

      <section>
        <h2 className="mb-3 text-sm font-medium uppercase tracking-wide text-slate-500">
          LLM calls
        </h2>
        <LlmCallsList calls={llmCalls} />
      </section>

      <section>
        <h2 className="mb-3 text-sm font-medium uppercase tracking-wide text-slate-500">
          Job events
        </h2>
        <JobEventsTimeline events={detail.events} />
      </section>
    </div>
  );
}
