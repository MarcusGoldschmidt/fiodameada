import type { RelationKind, ReviewStatus } from "../../api/types";
import { ENTITY_TYPES, RELATION_KINDS, REVIEW_STATUSES } from "./graphModel";

interface GraphFiltersProps {
  entityTypeFilter: Set<string>;
  relationKindFilter: Set<RelationKind>;
  reviewStatusFilter: Set<ReviewStatus>;
  nodeCount: number;
  linkCount: number;
  loading: boolean;
  onToggleEntityType: (entityType: string) => void;
  onToggleRelationKind: (kind: RelationKind) => void;
  onToggleReviewStatus: (status: ReviewStatus) => void;
  onClearFilters: () => void;
  onRefresh: () => void;
}

function toggleSet<T>(set: Set<T>, value: T): Set<T> {
  const next = new Set(set);
  if (next.has(value)) {
    next.delete(value);
  } else {
    next.add(value);
  }
  return next;
}

export { toggleSet };

export function GraphFilters({
  entityTypeFilter,
  relationKindFilter,
  reviewStatusFilter,
  nodeCount,
  linkCount,
  loading,
  onToggleEntityType,
  onToggleRelationKind,
  onToggleReviewStatus,
  onClearFilters,
  onRefresh,
}: GraphFiltersProps) {
  const filtersActive =
    entityTypeFilter.size > 0 ||
    relationKindFilter.size > 0 ||
    reviewStatusFilter.size > 0;

  return (
    <div className="mb-4 space-y-3 rounded-lg border border-slate-800 bg-slate-900/60 p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-sm text-slate-400">
          {nodeCount} entidades · {linkCount} relações
        </p>
        <div className="flex gap-2">
          {filtersActive && (
            <button
              type="button"
              onClick={onClearFilters}
              className="rounded border border-slate-700 px-3 py-1 text-xs text-slate-300 hover:border-slate-500"
            >
              Limpar filtros
            </button>
          )}
          <button
            type="button"
            onClick={onRefresh}
            disabled={loading}
            className="rounded border border-cyan-800/60 bg-cyan-950/40 px-3 py-1 text-xs text-cyan-300 hover:border-cyan-600 disabled:opacity-50"
          >
            {loading ? "Atualizando…" : "Atualizar"}
          </button>
        </div>
      </div>

      <div>
        <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
          Tipo de entidade
        </p>
        <div className="flex flex-wrap gap-2">
          {ENTITY_TYPES.map((entityType) => {
            const active = entityTypeFilter.has(entityType);
            return (
              <button
                key={entityType}
                type="button"
                onClick={() => onToggleEntityType(entityType)}
                className={`rounded-full border px-2.5 py-0.5 text-xs capitalize ${
                  active
                    ? "border-cyan-600 bg-cyan-950/50 text-cyan-200"
                    : "border-slate-700 text-slate-400 hover:border-slate-500"
                }`}
              >
                {entityType}
              </button>
            );
          })}
        </div>
      </div>

      <div>
        <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
          Tipo de relação
        </p>
        <div className="flex flex-wrap gap-2">
          {RELATION_KINDS.map((kind) => {
            const active = relationKindFilter.has(kind);
            return (
              <button
                key={kind}
                type="button"
                onClick={() => onToggleRelationKind(kind)}
                className={`rounded-full border px-2.5 py-0.5 text-xs ${
                  active
                    ? "border-emerald-600 bg-emerald-950/50 text-emerald-200"
                    : "border-slate-700 text-slate-400 hover:border-slate-500"
                }`}
              >
                {kind}
              </button>
            );
          })}
        </div>
      </div>

      <div>
        <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
          Status da relação
        </p>
        <div className="flex flex-wrap gap-2">
          {REVIEW_STATUSES.map((status) => {
            const active = reviewStatusFilter.has(status);
            return (
              <button
                key={status}
                type="button"
                onClick={() => onToggleReviewStatus(status)}
                className={`rounded-full border px-2.5 py-0.5 text-xs ${
                  active
                    ? "border-violet-600 bg-violet-950/50 text-violet-200"
                    : "border-slate-700 text-slate-400 hover:border-slate-500"
                }`}
              >
                {status}
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
