import type { SourceLoaderRunView } from "../../api/types";
import { StatusBadge } from "../StatusBadge";
import { MetricChip } from "./MetricCard";

export function LoaderRunCard({ run }: { run: SourceLoaderRunView }) {
  return (
    <div className="rounded-lg border border-slate-800 bg-slate-950/60 p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <p className="font-medium text-slate-200">{run.source_name}</p>
          <p className="text-xs text-slate-500">{run.label}</p>
        </div>
        {run.status && <StatusBadge value={run.status} />}
      </div>
      <div className="mt-3 flex flex-wrap gap-2">
        <MetricChip
          label="active pag."
          value={run.active_paginations}
          color="bg-cyan-500/10 text-cyan-300"
        />
        {run.failed_paginations > 0 && (
          <MetricChip
            label="failed pag."
            value={run.failed_paginations}
            color="bg-red-500/10 text-red-300"
          />
        )}
      </div>
      {run.run_id && (
        <p
          className="mt-2 truncate font-mono text-xs text-slate-600"
          title={run.run_id}
        >
          {run.run_id}
        </p>
      )}
    </div>
  );
}
