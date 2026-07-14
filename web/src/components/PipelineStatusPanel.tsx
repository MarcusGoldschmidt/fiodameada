import { Link } from "react-router-dom";
import type { CaseStatusView } from "../api/types";
import type { JobView } from "../api/types";
import { StatusBadge } from "./StatusBadge";
import { ActiveJobsTable } from "./pipeline/ActiveJobsTable";
import { JobMetricsRow } from "./pipeline/JobMetricsRow";
import { LoaderRunCard } from "./pipeline/LoaderRunCard";
import { PipelineStages } from "./pipeline/PipelineStages";
import { TimingBarChart } from "./pipeline/TimingBarChart";

export function PipelineStatusPanel({
  status,
  activeJobs,
  caseId,
}: {
  status: CaseStatusView;
  activeJobs: JobView[];
  caseId: string;
}) {
  return (
    <div className="space-y-6">
      <div className="flex items-center gap-3">
        <h2 className="text-xl font-semibold">Pipeline</h2>
        <StatusBadge value={status.phase} kind="phase" />
        <span
          className="ml-auto flex items-center gap-2 text-xs text-slate-500"
          title="Live updates"
        >
          <span className="relative flex h-2 w-2">
            <span className="absolute inline-flex h-full w-full animate-ping rounded-full bg-cyan-400 opacity-60" />
            <span className="relative inline-flex h-2 w-2 rounded-full bg-cyan-400" />
          </span>
          Live
        </span>
      </div>

      <JobMetricsRow status={status} />

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <h3 className="mb-4 text-sm font-medium uppercase tracking-wide text-slate-500">
          Pipeline stages
        </h3>
        <PipelineStages topics={status.topics} />
      </section>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <div className="mb-4 flex items-center justify-between gap-3">
          <h3 className="text-sm font-medium uppercase tracking-wide text-slate-500">
            Active jobs
          </h3>
          <Link
            to={`/cases/${encodeURIComponent(caseId)}/jobs?status=Running`}
            className="text-xs text-cyan-300 hover:underline"
          >
            View all →
          </Link>
        </div>
        <ActiveJobsTable jobs={activeJobs} />
      </section>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <h3 className="mb-4 text-sm font-medium uppercase tracking-wide text-slate-500">
          Loader runs
        </h3>
        {status.loader_runs.length === 0 ? (
          <p className="text-sm text-slate-500">Waiting for loader runs</p>
        ) : (
          <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
            {status.loader_runs.map((run) => (
              <LoaderRunCard key={run.source_id} run={run} />
            ))}
          </div>
        )}
      </section>

      <section className="rounded-xl border border-slate-800 bg-slate-900/50 p-4">
        <h3 className="mb-4 text-sm font-medium uppercase tracking-wide text-slate-500">
          Timing by type
        </h3>
        <TimingBarChart
          jobTimings={status.job_timings ?? []}
          loaderTimings={status.loader_timings}
          extractorTimings={status.extractor_timings}
        />
      </section>
    </div>
  );
}
