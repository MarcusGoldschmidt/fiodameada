import {
  ENTITY_COLORS,
  ENTITY_TYPES,
  REVIEW_STATUS_COLORS,
  REVIEW_STATUSES,
} from "./graphModel";

export function GraphLegend() {
  return (
    <div className="pointer-events-none absolute bottom-3 left-3 z-10 max-w-[220px] rounded-lg border border-slate-800/80 bg-slate-950/85 p-3 text-xs shadow-lg backdrop-blur">
      <p className="mb-2 font-medium uppercase tracking-wide text-slate-500">
        Legenda
      </p>
      <div className="mb-3 space-y-1">
        <p className="text-slate-500">Entidades</p>
        {ENTITY_TYPES.map((entityType) => (
          <div key={entityType} className="flex items-center gap-2">
            <span
              className="inline-block h-2.5 w-2.5 shrink-0 rounded-full"
              style={{ backgroundColor: ENTITY_COLORS[entityType] ?? "#64748b" }}
            />
            <span className="capitalize text-slate-400">{entityType}</span>
          </div>
        ))}
      </div>
      <div className="space-y-1">
        <p className="text-slate-500">Status da relação</p>
        {REVIEW_STATUSES.map((status) => (
          <div key={status} className="flex items-center gap-2">
            <span
              className="inline-block h-1 w-4 shrink-0 rounded"
              style={{ backgroundColor: REVIEW_STATUS_COLORS[status] }}
            />
            <span className="text-slate-400">{status}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
