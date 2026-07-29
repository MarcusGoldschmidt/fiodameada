import { useEffect, useState } from "react";
import { useParams, useSearchParams } from "react-router-dom";
import { api } from "../api/client";
import type { CaseView, JobView } from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { JobsTable } from "../components/jobs/JobsTable";
import {
  PIPELINE_TOPIC_ORDER,
  topicLabel,
} from "../components/pipeline/format";

const JOB_STATUSES = [
  "Queued",
  "Running",
  "Retrying",
  "Completed",
  "Dead",
  "Cancelled",
  "Skipped",
] as const;

const POLL_INTERVAL_MS = 2000;

export function JobsPage() {
  const { caseId } = useParams();
  const [searchParams, setSearchParams] = useSearchParams();
  const statusFilter = searchParams.get("status") ?? "";
  const topicFilter = searchParams.get("topic") ?? "";

  const [jobs, setJobs] = useState<JobView[]>([]);
  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [reprocessingId, setReprocessingId] = useState<string | null>(null);
  const [bulkReprocessing, setBulkReprocessing] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const shouldPoll =
    statusFilter === "Queued" ||
    statusFilter === "Running" ||
    statusFilter === "Retrying";

  useEffect(() => {
    if (!caseId) return;

    let cancelled = false;

    const load = (showLoading: boolean) => {
      if (showLoading) setLoading(true);
      Promise.all([
        api.listJobs(caseId, {
          status: statusFilter || undefined,
          topic: topicFilter || undefined,
        }),
        api.getCase(caseId),
      ])
        .then(([jobsData, caseData]) => {
          if (cancelled) return;
          setJobs(jobsData);
          setCaseView(caseData);
          setError(null);
        })
        .catch((err) => {
          if (cancelled) return;
          setError(err instanceof Error ? err.message : "failed");
        })
        .finally(() => {
          if (!cancelled) setLoading(false);
        });
    };

    load(true);
    if (!shouldPoll) return () => { cancelled = true; };

    const interval = setInterval(() => load(false), POLL_INTERVAL_MS);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, [caseId, statusFilter, topicFilter, shouldPoll]);

  useEffect(() => {
    setBulkReprocessing(false);
    setReprocessingId(null);
  }, [statusFilter, topicFilter]);

  function updateFilter(key: "status" | "topic", value: string) {
    const next = new URLSearchParams(searchParams);
    if (value) {
      next.set(key, value);
    } else {
      next.delete(key);
    }
    setSearchParams(next, { replace: true });
  }

  async function handleReprocessJob(jobId: string) {
    setActionError(null);
    setReprocessingId(jobId);
    try {
      await api.reprocessJob(jobId);
      const next = new URLSearchParams(searchParams);
      next.set("status", "Queued");
      setSearchParams(next, { replace: true });
    } catch (err) {
      setActionError(err instanceof Error ? err.message : "reprocess failed");
      setReprocessingId(null);
    }
  }

  async function handleBulkReprocess() {
    if (!caseId || jobs.length === 0) return;
    const label = topicFilter ? ` for topic ${topicLabel(topicFilter)}` : "";
    if (
      !window.confirm(
        `Reprocess all ${jobs.length} dead job(s)${label}? Attempts will be reset.`,
      )
    ) {
      return;
    }

    setActionError(null);
    setBulkReprocessing(true);
    try {
      await api.reprocessDeadJobs(caseId, topicFilter || undefined);
      const next = new URLSearchParams(searchParams);
      next.set("status", "Queued");
      setSearchParams(next, { replace: true });
    } catch (err) {
      setActionError(err instanceof Error ? err.message : "reprocess failed");
      setBulkReprocessing(false);
    }
  }

  if (!caseId) return null;
  if (loading) return <p className="text-slate-400">Loading jobs…</p>;
  if (error) return <p className="text-red-400">{error}</p>;

  const showBulkReprocess = statusFilter === "Dead" && jobs.length > 0;

  return (
    <div>
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          {
            label: caseView?.name ?? caseId,
            to: `/cases/${encodeURIComponent(caseId)}`,
          },
          { label: "Jobs" },
        ]}
      />

      <div className="mb-4 flex flex-wrap items-end justify-between gap-4">
        <h1 className="text-2xl font-semibold">Jobs</h1>
        <div className="flex flex-wrap items-center gap-3">
          {showBulkReprocess && (
            <button
              type="button"
              onClick={() => void handleBulkReprocess()}
              disabled={bulkReprocessing}
              className="rounded-lg border border-orange-500/40 px-3 py-1.5 text-sm text-orange-300 transition hover:bg-orange-500/10 disabled:opacity-40"
            >
              {bulkReprocessing
                ? "Reprocessing…"
                : `Reprocess all (${jobs.length})`}
            </button>
          )}
          <label className="flex items-center gap-2 text-sm text-slate-400">
            Status
            <select
              value={statusFilter}
              onChange={(e) => updateFilter("status", e.target.value)}
              className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-slate-200"
            >
              <option value="">All</option>
              {JOB_STATUSES.map((status) => (
                <option key={status} value={status}>
                  {status}
                </option>
              ))}
            </select>
          </label>
          <label className="flex items-center gap-2 text-sm text-slate-400">
            Topic
            <select
              value={topicFilter}
              onChange={(e) => updateFilter("topic", e.target.value)}
              className="rounded-lg border border-slate-700 bg-slate-900 px-3 py-1.5 text-sm text-slate-200"
            >
              <option value="">All topics</option>
              {PIPELINE_TOPIC_ORDER.map((topic) => (
                <option key={topic} value={topic}>
                  {topicLabel(topic)}
                </option>
              ))}
            </select>
          </label>
        </div>
      </div>

      {actionError && (
        <p className="mb-3 text-sm text-red-400">{actionError}</p>
      )}

      {shouldPoll && (
        <p className="mb-3 text-xs text-slate-500">
          Auto-refreshing every {POLL_INTERVAL_MS / 1000}s
        </p>
      )}

      <div className="overflow-hidden rounded-xl border border-slate-800">
        <JobsTable
          jobs={jobs}
          onReprocess={
            statusFilter === "Dead"
              ? (jobId) => void handleReprocessJob(jobId)
              : undefined
          }
          reprocessingId={reprocessingId}
        />
      </div>
    </div>
  );
}
