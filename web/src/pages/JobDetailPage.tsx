import { useEffect, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, JobDetailView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { JsonBlock } from "../components/JsonBlock";
import { JobEventsTimeline } from "../components/jobs/JobEventsTimeline";
import { StatusBadge } from "../components/StatusBadge";
import { topicLabel } from "../components/pipeline/format";

function formatTimestamp(iso: string | null | undefined): string {
  if (!iso) return "—";
  return new Date(iso).toLocaleString();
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

export function JobDetailPage() {
  const { jobId } = useParams();
  const [detail, setDetail] = useState<JobDetailView | null>(null);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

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
            to: `/cases/${encodeURIComponent(detail.case_id)}/status`,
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
      </div>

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
          Job events
        </h2>
        <JobEventsTimeline events={detail.events} />
      </section>
    </div>
  );
}
