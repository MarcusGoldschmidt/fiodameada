import { Link } from "react-router-dom";
import type { JobView } from "../../api/types";
import { StatusBadge } from "../StatusBadge";
import { formatRelativeTime, topicLabel } from "../pipeline/format";

function formatDuration(ms: number | null | undefined): string {
  if (ms == null) return "—";
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(1)}s`;
}

export function JobsTable({ jobs }: { jobs: JobView[] }) {
  if (jobs.length === 0) {
    return (
      <p className="py-6 text-center text-sm text-slate-500">No jobs found</p>
    );
  }

  return (
    <div className="overflow-x-auto">
      <table className="min-w-full text-left text-sm">
        <thead className="bg-slate-900/80 text-xs uppercase tracking-wide text-slate-500">
          <tr>
            <th className="px-4 py-3 font-medium">Topic</th>
            <th className="px-4 py-3 font-medium">Kind</th>
            <th className="px-4 py-3 font-medium">Status</th>
            <th className="px-4 py-3 font-medium">Attempts</th>
            <th className="px-4 py-3 font-medium">Worker</th>
            <th className="px-4 py-3 font-medium">Created</th>
            <th className="px-4 py-3 font-medium">Duration</th>
          </tr>
        </thead>
        <tbody>
          {jobs.map((job) => (
            <tr
              key={job.id}
              className="border-t border-slate-800 hover:bg-slate-900/40"
            >
              <td className="px-4 py-3">
                <Link
                  to={`/jobs/${encodeURIComponent(job.id)}`}
                  className="font-medium text-cyan-300 hover:underline"
                >
                  {topicLabel(job.topic)}
                </Link>
              </td>
              <td className="px-4 py-3 font-mono text-xs text-slate-400">
                {job.kind}
              </td>
              <td className="px-4 py-3">
                <StatusBadge value={String(job.status)} />
              </td>
              <td className="px-4 py-3 tabular-nums text-slate-400">
                {job.attempts}/{job.max_attempts}
              </td>
              <td className="px-4 py-3 font-mono text-xs text-slate-400">
                {job.worker_id ?? "—"}
              </td>
              <td className="px-4 py-3 text-slate-400">
                {formatRelativeTime(job.created_at)}
              </td>
              <td className="px-4 py-3 tabular-nums text-slate-400">
                {formatDuration(job.duration_ms)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
