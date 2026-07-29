import { useState } from "react";
import type { AskToolingView } from "../../api/types";
import { JsonBlock } from "../JsonBlock";

interface ToolingPanelProps {
  tooling: AskToolingView;
  caseId: string;
}

function formatScore(score: number): string {
  if (score >= 10) return score.toFixed(1);
  return score.toFixed(2);
}

export function ToolingPanel({ tooling, caseId }: ToolingPanelProps) {
  const [detailsOpen, setDetailsOpen] = useState(false);

  const factCount = tooling.graph_context.filter((hit) => hit.kind === "fact").length;
  const communityCount = tooling.graph_context.filter(
    (hit) => hit.kind === "community",
  ).length;

  return (
    <div className="mt-3 space-y-3 border-t border-slate-800 pt-3">
      <p className="text-xs font-medium uppercase tracking-wide text-slate-500">
        Tooling interno
      </p>
      <p className="text-xs text-slate-400">
        RAG: {tooling.hits.length} chunks · GraphRAG: {factCount} fatos
        {communityCount > 0 ? ` + ${communityCount} comunidades` : ""} · {tooling.model}
      </p>
      <p className="text-xs text-slate-500">
        Modo {tooling.effective_mode} (top {tooling.top_k})
      </p>
      {tooling.justification && (
        <p className="text-xs italic text-slate-500">{tooling.justification}</p>
      )}

      {tooling.hits.length > 0 && (
        <div>
          <p className="mb-2 text-xs font-medium text-slate-400">Chunks (RAG)</p>
          <div className="space-y-2">
            {tooling.hits.slice(0, 5).map((hit) => (
              <div
                key={hit.chunk_id}
                className="rounded-lg border border-slate-800 bg-slate-950/50 px-3 py-2"
              >
                <div className="flex flex-wrap items-center gap-2 text-xs">
                  <span className="rounded-full border border-cyan-500/20 bg-cyan-500/10 px-2 py-0.5 text-cyan-300">
                    {formatScore(hit.score)}
                  </span>
                  <a
                    href={`/evidences/${encodeURIComponent(hit.evidence_id)}`}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="text-cyan-300 hover:underline"
                  >
                    {hit.source_key || hit.evidence_id}
                  </a>
                </div>
                <p className="mt-1 line-clamp-2 text-xs text-slate-400">{hit.text}</p>
              </div>
            ))}
          </div>
        </div>
      )}

      {tooling.graph_context.length > 0 && (
        <div>
          <p className="mb-2 text-xs font-medium text-slate-400">Grafo (GraphRAG)</p>
          <div className="space-y-2">
            {tooling.graph_context.slice(0, 5).map((hit, index) => (
              <div
                key={`${hit.kind}-${index}`}
                className="rounded-lg border border-slate-800 bg-slate-950/50 px-3 py-2"
              >
                <div className="flex flex-wrap items-center gap-2 text-xs">
                  <span className="rounded-full border border-violet-500/20 bg-violet-500/10 px-2 py-0.5 text-violet-300">
                    {hit.kind} · {formatScore(hit.score)}
                  </span>
                  {hit.entity_ids?.map((entityId) => (
                    <a
                      key={entityId}
                      href={`/cases/${encodeURIComponent(caseId)}/graph?entity=${encodeURIComponent(entityId)}`}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="text-violet-300 hover:underline"
                    >
                      {entityId}
                    </a>
                  ))}
                </div>
                <p className="mt-1 line-clamp-3 text-xs text-slate-400">{hit.text}</p>
              </div>
            ))}
          </div>
        </div>
      )}

      <button
        type="button"
        onClick={() => setDetailsOpen((open) => !open)}
        className="text-xs text-slate-500 hover:text-cyan-300"
      >
        {detailsOpen ? "Ocultar JSON" : "Ver JSON completo"}
      </button>
      {detailsOpen && <JsonBlock value={tooling} />}
    </div>
  );
}
