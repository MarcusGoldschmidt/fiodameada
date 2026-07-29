import type { CommunityView } from "../../api/types";

interface CommunitiesPanelProps {
  communities: CommunityView[];
  activeCommunityId: string | null;
  loading: boolean;
  isolateMode: boolean;
  onSelect: (communityId: string | null) => void;
  onToggleIsolate: () => void;
}

function truncateSummary(text: string, max = 120): string {
  if (text.length <= max) return text;
  return `${text.slice(0, max - 1)}…`;
}

export function CommunitiesPanel({
  communities,
  activeCommunityId,
  loading,
  isolateMode,
  onSelect,
  onToggleIsolate,
}: CommunitiesPanelProps) {
  return (
    <aside className="w-full shrink-0 rounded-lg border border-slate-800 bg-slate-900/60 lg:w-60">
      <div className="border-b border-slate-800 px-3 py-2">
        <div className="flex items-center justify-between gap-2">
          <p className="text-xs font-medium uppercase tracking-wide text-slate-500">
            Comunidades
          </p>
          {activeCommunityId && (
            <button
              type="button"
              onClick={() => onSelect(null)}
              className="text-xs text-slate-500 hover:text-slate-300"
            >
              Limpar
            </button>
          )}
        </div>
        {activeCommunityId && (
          <button
            type="button"
            onClick={onToggleIsolate}
            className={`mt-2 w-full rounded border px-2 py-1 text-xs ${
              isolateMode
                ? "border-violet-600 bg-violet-950/50 text-violet-200"
                : "border-slate-700 text-slate-400 hover:border-slate-500"
            }`}
          >
            {isolateMode ? "Mostrar grafo completo" : "Isolar comunidade"}
          </button>
        )}
      </div>

      <div className="max-h-[60vh] overflow-y-auto p-2">
        {loading && communities.length === 0 && (
          <p className="px-1 py-2 text-xs text-slate-500">Carregando…</p>
        )}
        {!loading && communities.length === 0 && (
          <p className="px-1 py-2 text-xs text-slate-500">
            Nenhuma comunidade. Execute o job{" "}
            <code className="text-cyan-300">update_graph</code>.
          </p>
        )}
        <ul className="space-y-2">
          {communities.map((community) => {
            const active = community.id === activeCommunityId;
            return (
              <li key={community.id}>
                <button
                  type="button"
                  onClick={() => onSelect(active ? null : community.id)}
                  className={`w-full rounded-lg border px-3 py-2 text-left transition ${
                    active
                      ? "border-violet-600 bg-violet-950/40"
                      : "border-slate-800 bg-slate-950/40 hover:border-slate-600"
                  }`}
                >
                  <p className="text-sm font-medium text-slate-200">{community.label}</p>
                  <p className="mt-0.5 text-xs text-slate-500">
                    {community.member_count} membros · {community.relation_ids.length} relações
                  </p>
                  {community.summary && (
                    <p className="mt-1 line-clamp-3 text-xs text-slate-400">
                      {truncateSummary(community.summary)}
                    </p>
                  )}
                </button>
              </li>
            );
          })}
        </ul>
      </div>
    </aside>
  );
}
