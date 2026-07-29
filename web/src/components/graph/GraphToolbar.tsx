import type { GraphNode } from "../../api/types";

export type GraphViewMode = "full" | "focus";

interface GraphToolbarProps {
  searchQuery: string;
  searchResults: GraphNode[];
  viewMode: GraphViewMode;
  subgraphDepth: number;
  focusEntityId: string | null;
  onSearchChange: (query: string) => void;
  onSelectSearchResult: (nodeId: string) => void;
  onViewModeChange: (mode: GraphViewMode) => void;
  onDepthChange: (depth: number) => void;
  onFocusNeighborhood: () => void;
  onZoomIn: () => void;
  onZoomOut: () => void;
  onZoomFit: () => void;
}

export function GraphToolbar({
  searchQuery,
  searchResults,
  viewMode,
  subgraphDepth,
  focusEntityId,
  onSearchChange,
  onSelectSearchResult,
  onViewModeChange,
  onDepthChange,
  onFocusNeighborhood,
  onZoomIn,
  onZoomOut,
  onZoomFit,
}: GraphToolbarProps) {
  return (
    <div className="mb-4 flex flex-wrap items-start gap-3 rounded-lg border border-slate-800 bg-slate-900/60 p-3">
      <div className="relative min-w-[200px] flex-1">
        <input
          type="search"
          value={searchQuery}
          onChange={(event) => onSearchChange(event.target.value)}
          placeholder="Buscar entidade…"
          className="w-full rounded border border-slate-700 bg-slate-950/60 px-3 py-1.5 text-sm text-slate-200 placeholder:text-slate-500 focus:border-cyan-600 focus:outline-none"
        />
        {searchQuery.trim() && searchResults.length > 0 && (
          <ul className="absolute z-20 mt-1 max-h-48 w-full overflow-y-auto rounded border border-slate-700 bg-slate-950 shadow-lg">
            {searchResults.slice(0, 8).map((node) => (
              <li key={node.id}>
                <button
                  type="button"
                  onClick={() => onSelectSearchResult(node.id)}
                  className="block w-full px-3 py-2 text-left text-sm hover:bg-slate-900"
                >
                  <span className="text-slate-200">{node.display_name}</span>
                  <span className="ml-2 text-xs capitalize text-slate-500">
                    {node.entity_type}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
        {searchQuery.trim() && searchResults.length === 0 && (
          <p className="absolute z-20 mt-1 w-full rounded border border-slate-700 bg-slate-950 px-3 py-2 text-xs text-slate-500">
            Nenhuma entidade encontrada
          </p>
        )}
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <div className="flex rounded border border-slate-700">
          <button
            type="button"
            onClick={() => onViewModeChange("full")}
            className={`px-3 py-1.5 text-xs ${
              viewMode === "full"
                ? "bg-cyan-950/50 text-cyan-200"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            Grafo completo
          </button>
          <button
            type="button"
            onClick={() => onViewModeChange("focus")}
            disabled={!focusEntityId}
            className={`px-3 py-1.5 text-xs disabled:opacity-40 ${
              viewMode === "focus"
                ? "bg-cyan-950/50 text-cyan-200"
                : "text-slate-400 hover:text-slate-200"
            }`}
          >
            Foco
          </button>
        </div>

        <label className="flex items-center gap-1.5 text-xs text-slate-400">
          Profundidade
          <select
            value={subgraphDepth}
            onChange={(event) => onDepthChange(Number(event.target.value))}
            className="rounded border border-slate-700 bg-slate-950/60 px-2 py-1 text-slate-200"
          >
            <option value={1}>1</option>
            <option value={2}>2</option>
            <option value={3}>3</option>
          </select>
        </label>

        {focusEntityId && viewMode === "full" && (
          <button
            type="button"
            onClick={onFocusNeighborhood}
            className="rounded border border-violet-800/60 bg-violet-950/40 px-3 py-1.5 text-xs text-violet-200 hover:border-violet-600"
          >
            Focar vizinhança
          </button>
        )}

        <div className="flex rounded border border-slate-700">
          <button
            type="button"
            onClick={onZoomOut}
            className="px-2.5 py-1.5 text-xs text-slate-400 hover:text-slate-200"
            title="Zoom out"
          >
            −
          </button>
          <button
            type="button"
            onClick={onZoomFit}
            className="border-x border-slate-700 px-2.5 py-1.5 text-xs text-slate-400 hover:text-slate-200"
            title="Ajustar"
          >
            Ajustar
          </button>
          <button
            type="button"
            onClick={onZoomIn}
            className="px-2.5 py-1.5 text-xs text-slate-400 hover:text-slate-200"
            title="Zoom in"
          >
            +
          </button>
        </div>
      </div>
    </div>
  );
}
