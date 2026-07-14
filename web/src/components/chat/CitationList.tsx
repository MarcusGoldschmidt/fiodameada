import type { RagCitationView } from "../../api/types";

interface CitationListProps {
  citations: RagCitationView[];
}

export function CitationList({ citations }: CitationListProps) {
  return (
    <div className="mt-3 space-y-2 border-t border-slate-800 pt-3">
      <p className="text-xs font-medium uppercase tracking-wide text-slate-500">
        Evidências
      </p>
      {citations.map((citation, index) => (
        <div
          key={`${citation.chunk_id}-${index}`}
          className="rounded-lg border border-slate-800 bg-slate-950/50 px-3 py-2"
        >
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <a
              href={`/evidences/${encodeURIComponent(citation.evidence_id)}`}
              target="_blank"
              rel="noopener noreferrer"
              className="font-medium text-cyan-300 hover:underline"
            >
              {citation.source_key ?? citation.evidence_id}
            </a>
            {citation.artifact_id && (
              <a
                href={`/artifacts/${encodeURIComponent(citation.artifact_id)}`}
                target="_blank"
                rel="noopener noreferrer"
                className="text-slate-400 hover:text-cyan-300 hover:underline"
              >
                artefato
              </a>
            )}
            <span className="rounded-full border border-cyan-500/20 bg-cyan-500/10 px-2 py-0.5 text-cyan-300">
              {(citation.confidence * 100).toFixed(0)}%
            </span>
          </div>
          {citation.quote && (
            <p className="mt-1 text-xs leading-relaxed text-slate-400">
              &ldquo;{citation.quote}&rdquo;
            </p>
          )}
        </div>
      ))}
    </div>
  );
}
