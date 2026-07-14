import { Link } from "react-router-dom";
import type { JobView } from "../../api/types";
import { StatusBadge } from "../StatusBadge";
import { formatRelativeTime, topicLabel } from "./format";

export function ActiveJobsTable({ jobs }: { jobs: JobView[] }) {
  if (jobs.length === 0) {
    return (
      <p className="py-6 text-center text-sm text-slate-500">
        No jobs running
      </p>
    );
  }

  return (
    <div className="overflow-x-auto">
      <table className="min-w-full text-left text-sm">
        <thead className="text-xs uppercase tracking-wide text-slate-500">
          <tr>
            <th className="px-3 py-2 font-medium">Topic</th>
            <th className="px-3 py-2 font-medium">Status</th>
            <th className="px-3 py-2 font-medium">Worker</th>
            <th className="px-3 py-2 font-medium">Attempts</th>
            <th className="px-3 py-2 font-medium">Since</th>
          </tr>
        </thead>
        <tbody>
          {jobs.map((job) => (
            <tr
              key={job.id}
              className="border-t border-slate-800/80 hover:bg-slate-900/40"
            >
              <td className="px-3 py-2.5 font-medium text-slate-200">
                <Link
                  to={`/jobs/${encodeURIComponent(job.id)}`}
                  className="text-cyan-300 hover:underline"
                >
                  {topicLabel(job.topic)}
                </Link>
              </td>
              <td className="px-3 py-2.5">
                <StatusBadge value={String(job.status)} />
              </td>
              <td className="px-3 py-2.5 font-mono text-xs text-slate-400">
                {job.worker_id ?? "—"}
              </td>
              <td className="px-3 py-2.5 tabular-nums text-slate-400">
                {job.attempts}/{job.max_attempts}
              </td>
              <td className="px-3 py-2.5 text-slate-400">
                {job.started_at
                  ? formatRelativeTime(job.started_at)
                  : formatRelativeTime(job.updated_at)}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
