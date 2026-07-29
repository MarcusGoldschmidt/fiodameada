import { useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../../api/client";
import type { EntityDetailView } from "../../api/types";
import { JsonBlock } from "../JsonBlock";

interface EntityDetailPanelProps {
  caseId: string;
  entityId: string | null;
  onClose: () => void;
  onFocusNeighborhood?: () => void;
}

export function EntityDetailPanel({
  caseId,
  entityId,
  onClose,
  onFocusNeighborhood,
}: EntityDetailPanelProps) {
  const [detail, setDetail] = useState<EntityDetailView | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!entityId) {
      setDetail(null);
      setError(null);
      return;
    }

    setLoading(true);
    setError(null);
    api
      .getEntityDetail(caseId, entityId)
      .then(setDetail)
      .catch((err: Error) => {
        setDetail(null);
        setError(err.message);
      })
      .finally(() => setLoading(false));
  }, [caseId, entityId]);

  if (!entityId) return null;

  return (
    <aside className="w-full shrink-0 rounded-lg border border-slate-800 bg-slate-900/80 p-4 lg:w-80">
      <div className="mb-3 flex items-start justify-between gap-2">
        <div>
          <p className="text-xs uppercase tracking-wide text-slate-500">Entidade</p>
          <h2 className="text-lg font-semibold text-slate-100">
            {detail?.display_name ?? entityId}
          </h2>
          {detail && (
            <p className="text-sm capitalize text-slate-400">{detail.entity_type}</p>
          )}
        </div>
        <button
          type="button"
          onClick={onClose}
          className="rounded border border-slate-700 px-2 py-0.5 text-xs text-slate-400 hover:border-slate-500"
        >
          Fechar
        </button>
      </div>

      {onFocusNeighborhood && (
        <button
          type="button"
          onClick={onFocusNeighborhood}
          className="mb-3 w-full rounded border border-violet-800/60 bg-violet-950/40 px-3 py-1.5 text-xs text-violet-200 hover:border-violet-600"
        >
          Focar vizinhança
        </button>
      )}

      {loading && <p className="text-sm text-slate-400">Carregando detalhes…</p>}
      {error && <p className="text-sm text-red-400">{error}</p>}

      {detail && !loading && (
        <div className="space-y-4">
          <div>
            <p className="mb-1 text-xs font-medium uppercase tracking-wide text-slate-500">
              Dados
            </p>
            <JsonBlock value={detail.data} />
          </div>

          <div>
            <p className="mb-2 text-xs font-medium uppercase tracking-wide text-slate-500">
              Menções ({detail.mentions.length})
            </p>
            {detail.mentions.length === 0 ? (
              <p className="text-sm text-slate-500">Nenhuma menção registrada.</p>
            ) : (
              <ul className="max-h-64 space-y-2 overflow-y-auto text-sm">
                {detail.mentions.map((mention) => (
                  <li
                    key={mention.id}
                    className="rounded border border-slate-800 bg-slate-950/60 p-2"
                  >
                    {mention.span_text && (
                      <p className="text-slate-300">{mention.span_text}</p>
                    )}
                    <p className="mt-1 text-xs text-slate-500">
                      {mention.confidence != null && (
                        <>confiança {(mention.confidence * 100).toFixed(0)}% · </>
                      )}
                      {mention.extractor}
                    </p>
                    {mention.evidence_id && (
                      <Link
                        to={`/evidences/${mention.evidence_id}`}
                        className="mt-1 inline-block text-xs text-cyan-400 hover:text-cyan-300"
                      >
                        Ver evidência
                      </Link>
                    )}
                    {mention.root_evidence_id && (
                      <Link
                        to={`/evidences/${mention.root_evidence_id}`}
                        className="mt-1 inline-block text-xs text-cyan-400 hover:text-cyan-300"
                      >
                        Ver evidência raiz
                      </Link>
                    )}
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      )}
    </aside>
  );
}
