import { Link } from "react-router-dom";
import type { RelationView } from "../../api/types";
import { StatusBadge } from "../StatusBadge";

interface RelationDetailPanelProps {
  relation: RelationView | null;
  onClose: () => void;
  onSelectEntity: (entityId: string) => void;
}

export function RelationDetailPanel({
  relation,
  onClose,
  onSelectEntity,
}: RelationDetailPanelProps) {
  if (!relation) return null;

  return (
    <aside className="w-full shrink-0 rounded-lg border border-slate-800 bg-slate-900/80 p-4 lg:w-80">
      <div className="mb-3 flex items-start justify-between gap-2">
        <div>
          <p className="text-xs uppercase tracking-wide text-slate-500">Relação</p>
          <h2 className="text-lg font-semibold text-slate-100">{relation.kind}</h2>
          <div className="mt-1 flex flex-wrap items-center gap-2">
            <StatusBadge value={relation.review_status} />
            <span className="text-xs text-slate-500">
              confiança {(relation.confidence * 100).toFixed(0)}%
            </span>
          </div>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="rounded border border-slate-700 px-2 py-0.5 text-xs text-slate-400 hover:border-slate-500"
        >
          Fechar
        </button>
      </div>

      <div className="space-y-4">
        <div>
          <p className="mb-1 text-xs font-medium uppercase tracking-wide text-slate-500">
            Entidades
          </p>
          <div className="space-y-1 text-sm">
            <button
              type="button"
              onClick={() => onSelectEntity(relation.from_id)}
              className="block w-full rounded border border-slate-800 bg-slate-950/60 px-2 py-1.5 text-left text-cyan-300 hover:border-cyan-700"
            >
              <span className="text-xs text-slate-500">de </span>
              {relation.from_id}
            </button>
            <button
              type="button"
              onClick={() => onSelectEntity(relation.to_id)}
              className="block w-full rounded border border-slate-800 bg-slate-950/60 px-2 py-1.5 text-left text-cyan-300 hover:border-cyan-700"
            >
              <span className="text-xs text-slate-500">para </span>
              {relation.to_id}
            </button>
          </div>
        </div>

        {relation.justification && (
          <div>
            <p className="mb-1 text-xs font-medium uppercase tracking-wide text-slate-500">
              Justificativa
            </p>
            <p className="text-sm text-slate-300">{relation.justification}</p>
          </div>
        )}

        {relation.evidence_ids.length > 0 && (
          <div>
            <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
              Evidências ({relation.evidence_ids.length})
            </p>
            <ul className="max-h-40 space-y-1 overflow-y-auto text-sm">
              {relation.evidence_ids.map((evidenceId) => (
                <li key={evidenceId}>
                  <Link
                    to={`/evidences/${encodeURIComponent(evidenceId)}`}
                    className="font-mono text-xs text-cyan-400 hover:text-cyan-300"
                  >
                    {evidenceId}
                  </Link>
                </li>
              ))}
            </ul>
          </div>
        )}

        {relation.mention_ids.length > 0 && (
          <div>
            <p className="mb-1 text-xs font-medium uppercase tracking-wide text-slate-500">
              Menções
            </p>
            <p className="text-xs text-slate-500">
              {relation.mention_ids.length} menção(ões) vinculada(s)
            </p>
          </div>
        )}
      </div>
    </aside>
  );
}
