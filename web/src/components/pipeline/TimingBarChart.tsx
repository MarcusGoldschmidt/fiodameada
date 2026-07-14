import type { KindTimingStats } from "../../api/types";
import { formatAvgMs, formatThroughput, topicLabel } from "./format";

function TimingSection({
  label,
  timings,
}: {
  label: string;
  timings: KindTimingStats[];
}) {
  if (timings.length === 0) return null;

  const maxMs = Math.max(...timings.map((t) => t.avg_duration_ms), 1);

  return (
    <div className="space-y-3">
      <h4 className="text-xs font-medium uppercase tracking-wide text-slate-500">
        {label}
      </h4>
      <div className="space-y-2">
        {timings.map((entry) => (
          <div key={entry.kind} className="grid grid-cols-[8rem_1fr_auto] items-center gap-3">
            <span className="truncate text-sm text-slate-300">{topicLabel(entry.kind)}</span>
            <div className="h-2 overflow-hidden rounded-full bg-slate-800">
              <div
                className="h-full rounded-full bg-violet-500/80"
                style={{
                  width: `${(entry.avg_duration_ms / maxMs) * 100}%`,
                }}
              />
            </div>
            <span className="text-xs tabular-nums text-slate-500">
              {formatAvgMs(entry.avg_duration_ms)} · {formatThroughput(entry.count_last_hour)} · {entry.count}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

export function TimingBarChart({
  jobTimings,
  loaderTimings,
  extractorTimings,
}: {
  jobTimings: KindTimingStats[];
  loaderTimings: KindTimingStats[];
  extractorTimings: KindTimingStats[];
}) {
  const hasData =
    jobTimings.length > 0 ||
    loaderTimings.length > 0 ||
    extractorTimings.length > 0;

  if (!hasData) {
    return <p className="text-sm text-slate-500">No completed runs yet</p>;
  }

  return (
    <div className="space-y-6">
      <TimingSection label="Jobs" timings={jobTimings} />
      <TimingSection label="Loaders" timings={loaderTimings} />
      <TimingSection label="Extractors" timings={extractorTimings} />
    </div>
  );
}
