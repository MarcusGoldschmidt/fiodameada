import type { CaseStatusView } from "../../api/types";
import { MetricCard, MetricChip } from "./MetricCard";

export function JobMetricsRow({ status }: { status: CaseStatusView }) {
  const activeLoaders = status.loader_runs.filter(
    (run) => run.status === "running" || run.status === "completed",
  ).length;
  const activePaginations = status.loader_runs.reduce(
    (sum, run) => sum + run.active_paginations,
    0,
  );
  const failedPaginations = status.loader_runs.reduce(
    (sum, run) => sum + run.failed_paginations,
    0,
  );

  return (
    <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <MetricCard label="Evidences" value={status.evidence_count} />
      <MetricCard
        label="Jobs"
        value={status.jobs.running}
        accent="text-cyan-300"
      >
        <MetricChip
          label="queued"
          value={status.jobs.queued}
          color="bg-yellow-500/10 text-yellow-300"
        />
        <MetricChip
          label="done"
          value={status.jobs.completed}
          color="bg-emerald-500/10 text-emerald-300"
        />
        <MetricChip
          label="dead"
          value={status.jobs.dead}
          color="bg-red-500/10 text-red-300"
        />
      </MetricCard>
      <MetricCard
        label="Extractors"
        value={status.extractors.running}
        accent="text-cyan-300"
      >
        <MetricChip
          label="pending"
          value={status.extractors.pending}
          color="bg-yellow-500/10 text-yellow-300"
        />
        <MetricChip
          label="done"
          value={status.extractors.completed}
          color="bg-emerald-500/10 text-emerald-300"
        />
        <MetricChip
          label="failed"
          value={status.extractors.failed}
          color="bg-red-500/10 text-red-300"
        />
      </MetricCard>
      <MetricCard label="Loaders" value={activeLoaders}>
        <MetricChip
          label="active pag."
          value={activePaginations}
          color="bg-cyan-500/10 text-cyan-300"
        />
        <MetricChip
          label="failed pag."
          value={failedPaginations}
          color="bg-red-500/10 text-red-300"
        />
      </MetricCard>
    </div>
  );
}
