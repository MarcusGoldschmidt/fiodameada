import type { MonitorPhase } from "../api/types";

const phaseStyles: Record<MonitorPhase, string> = {
  waiting: "bg-yellow-500/20 text-yellow-300 border-yellow-500/40",
  running: "bg-cyan-500/20 text-cyan-300 border-cyan-500/40",
  done: "bg-emerald-500/20 text-emerald-300 border-emerald-500/40",
  failed: "bg-red-500/20 text-red-300 border-red-500/40",
};

const statusStyles: Record<string, string> = {
  Collected: "bg-slate-500/20 text-slate-300",
  Queued: "bg-yellow-500/20 text-yellow-300",
  Running: "bg-cyan-500/20 text-cyan-300",
  Completed: "bg-emerald-500/20 text-emerald-300",
  Failed: "bg-red-500/20 text-red-300",
  Dead: "bg-red-500/20 text-red-300",
  Retrying: "bg-orange-500/20 text-orange-300",
  Skipped: "bg-slate-500/20 text-slate-400",
  Cancelled: "bg-slate-500/20 text-slate-400",
  Claimed: "bg-cyan-500/20 text-cyan-300",
  RetryScheduled: "bg-orange-500/20 text-orange-300",
  Requeued: "bg-orange-500/20 text-orange-300",
  LeaseExpired: "bg-amber-500/20 text-amber-300",
  running: "bg-cyan-500/20 text-cyan-300",
  completed: "bg-emerald-500/20 text-emerald-300",
  failed: "bg-red-500/20 text-red-300",
  pending: "bg-yellow-500/20 text-yellow-300",
};

export function StatusBadge({
  value,
  kind = "status",
}: {
  value: string;
  kind?: "phase" | "status";
}) {
  const style =
    kind === "phase"
      ? phaseStyles[value as MonitorPhase] ?? "bg-slate-700 text-slate-300"
      : statusStyles[value] ?? "bg-slate-700 text-slate-300";

  return (
    <span className={`inline-flex rounded-full border px-2 py-0.5 text-xs font-medium ${style}`}>
      {value}
    </span>
  );
}
