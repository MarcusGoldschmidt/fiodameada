import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Navigate, useParams, useSearchParams } from "react-router-dom";
import { api } from "../api/client";
import type {
  CaseView,
  CommunityView,
  EntityView,
  GraphData,
  RelationKind,
  RelationView,
  ReviewStatus,
  SubgraphView,
} from "../api/types";
import { Breadcrumbs } from "../components/Breadcrumbs";
import { CommunitiesPanel } from "../components/graph/CommunitiesPanel";
import { EntityDetailPanel } from "../components/graph/EntityDetailPanel";
import {
  GraphCanvas,
  type GraphCanvasHandle,
} from "../components/graph/GraphCanvas";
import { GraphFilters, toggleSet } from "../components/graph/GraphFilters";
import { GraphLegend } from "../components/graph/GraphLegend";
import { GraphToolbar, type GraphViewMode } from "../components/graph/GraphToolbar";
import { RelationDetailPanel } from "../components/graph/RelationDetailPanel";
import {
  applyCommunityHighlight,
  buildGraphFromSubgraph,
  buildGraphModel,
  filterGraphModel,
  isolateCommunity,
  searchEntities,
} from "../components/graph/graphModel";

const LARGE_GRAPH_THRESHOLD = 300;

function parseViewMode(value: string | null): GraphViewMode {
  return value === "focus" ? "focus" : "full";
}

export function GraphPage() {
  const { caseId } = useParams();
  const [searchParams, setSearchParams] = useSearchParams();
  const canvasRef = useRef<GraphCanvasHandle>(null);

  const [caseView, setCaseView] = useState<CaseView | null>(null);
  const [entities, setEntities] = useState<EntityView[]>([]);
  const [relations, setRelations] = useState<RelationView[]>([]);
  const [communities, setCommunities] = useState<CommunityView[]>([]);
  const [subgraph, setSubgraph] = useState<SubgraphView | null>(null);
  const [loading, setLoading] = useState(true);
  const [communitiesLoading, setCommunitiesLoading] = useState(true);
  const [subgraphLoading, setSubgraphLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [selectedNodeId, setSelectedNodeId] = useState<string | null>(
    () => searchParams.get("entity"),
  );
  const [selectedLinkId, setSelectedLinkId] = useState<string | null>(
    () => searchParams.get("relation"),
  );
  const [viewMode, setViewMode] = useState<GraphViewMode>(() =>
    parseViewMode(searchParams.get("mode")),
  );
  const [focusEntityId, setFocusEntityId] = useState<string | null>(
    () => searchParams.get("entity"),
  );
  const [subgraphDepth, setSubgraphDepth] = useState(() => {
    const depth = Number.parseInt(searchParams.get("depth") ?? "2", 10);
    return Number.isFinite(depth) && depth >= 1 && depth <= 3 ? depth : 2;
  });
  const [activeCommunityId, setActiveCommunityId] = useState<string | null>(
    () => searchParams.get("community"),
  );
  const [communityIsolate, setCommunityIsolate] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");

  const [entityTypeFilter, setEntityTypeFilter] = useState<Set<string>>(new Set());
  const [relationKindFilter, setRelationKindFilter] = useState<Set<RelationKind>>(
    new Set(),
  );
  const [reviewStatusFilter, setReviewStatusFilter] = useState<Set<ReviewStatus>>(
    new Set(),
  );

  const relationsById = useMemo(
    () => new Map(relations.map((relation) => [relation.id, relation])),
    [relations],
  );

  const activeCommunity = useMemo(
    () => communities.find((community) => community.id === activeCommunityId) ?? null,
    [communities, activeCommunityId],
  );

  const loadGraph = useCallback(async () => {
    if (!caseId) return;
    setLoading(true);
    setError(null);
    try {
      const [entityRows, relationRows] = await Promise.all([
        api.listEntities(caseId),
        api.listRelations(caseId),
      ]);
      setEntities(entityRows);
      setRelations(relationRows);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load graph");
    } finally {
      setLoading(false);
    }
  }, [caseId]);

  const loadCommunities = useCallback(async () => {
    if (!caseId) return;
    setCommunitiesLoading(true);
    try {
      const rows = await api.listCommunities(caseId);
      setCommunities(rows);
    } catch {
      setCommunities([]);
    } finally {
      setCommunitiesLoading(false);
    }
  }, [caseId]);

  const loadSubgraph = useCallback(
    async (entityId: string, depth: number) => {
      if (!caseId) return;
      setSubgraphLoading(true);
      try {
        const result = await api.getSubgraph(caseId, entityId, depth);
        setSubgraph(result);
      } catch (err) {
        setError(err instanceof Error ? err.message : "Failed to load subgraph");
        setSubgraph(null);
      } finally {
        setSubgraphLoading(false);
      }
    },
    [caseId],
  );

  useEffect(() => {
    if (!caseId) return;
    api
      .getCase(caseId)
      .then(setCaseView)
      .catch(() => setCaseView(null));
  }, [caseId]);

  useEffect(() => {
    loadGraph();
    loadCommunities();
  }, [loadGraph, loadCommunities]);

  useEffect(() => {
    if (viewMode !== "focus" || !focusEntityId) {
      setSubgraph(null);
      return;
    }
    loadSubgraph(focusEntityId, subgraphDepth);
  }, [viewMode, focusEntityId, subgraphDepth, loadSubgraph]);

  const fullGraph = useMemo(
    () => buildGraphModel(entities, relations),
    [entities, relations],
  );

  const baseGraphData = useMemo((): GraphData => {
    if (viewMode === "focus" && subgraph) {
      return buildGraphFromSubgraph(subgraph, relationsById);
    }
    return fullGraph;
  }, [viewMode, subgraph, relationsById, fullGraph]);

  const filteredGraph = useMemo(
    () =>
      filterGraphModel(baseGraphData, {
        entityTypes: entityTypeFilter,
        relationKinds: relationKindFilter,
        reviewStatuses: reviewStatusFilter,
      }),
    [baseGraphData, entityTypeFilter, relationKindFilter, reviewStatusFilter],
  );

  const graphData = useMemo(() => {
    if (communityIsolate && activeCommunity) {
      return isolateCommunity(filteredGraph, activeCommunity);
    }
    return applyCommunityHighlight(filteredGraph, activeCommunity);
  }, [filteredGraph, activeCommunity, communityIsolate]);

  const searchResults = useMemo(
    () => searchEntities(fullGraph.nodes, searchQuery),
    [fullGraph.nodes, searchQuery],
  );

  const selectedRelation = selectedLinkId
    ? (relationsById.get(selectedLinkId) ?? null)
    : null;

  const syncUrl = useCallback(
    (updates: {
      entity?: string | null;
      relation?: string | null;
      community?: string | null;
      mode?: GraphViewMode;
      depth?: number;
    }) => {
      setSearchParams((current) => {
        const next = new URLSearchParams(current);

        if (updates.entity !== undefined) {
          if (updates.entity) next.set("entity", updates.entity);
          else next.delete("entity");
        }
        if (updates.relation !== undefined) {
          if (updates.relation) next.set("relation", updates.relation);
          else next.delete("relation");
        }
        if (updates.community !== undefined) {
          if (updates.community) next.set("community", updates.community);
          else next.delete("community");
        }
        if (updates.mode !== undefined) {
          if (updates.mode === "focus") next.set("mode", "focus");
          else next.delete("mode");
        }
        if (updates.depth !== undefined) {
          next.set("depth", String(updates.depth));
        }

        return next;
      });
    },
    [setSearchParams],
  );

  const handleNodeSelect = useCallback(
    (nodeId: string | null) => {
      setSelectedNodeId(nodeId);
      setSelectedLinkId(null);
      setFocusEntityId(nodeId);
      syncUrl({ entity: nodeId, relation: null });
    },
    [syncUrl],
  );

  const handleLinkSelect = useCallback(
    (linkId: string | null) => {
      setSelectedLinkId(linkId);
      setSelectedNodeId(null);
      syncUrl({ relation: linkId, entity: null });
    },
    [syncUrl],
  );

  const handleViewModeChange = useCallback(
    (mode: GraphViewMode) => {
      setViewMode(mode);
      syncUrl({ mode });
    },
    [syncUrl],
  );

  const handleFocusNeighborhood = useCallback(() => {
    if (!focusEntityId) return;
    setViewMode("focus");
    syncUrl({ mode: "focus", entity: focusEntityId, depth: subgraphDepth });
  }, [focusEntityId, subgraphDepth, syncUrl]);

  const handleSelectSearchResult = useCallback(
    (nodeId: string) => {
      setSearchQuery("");
      handleNodeSelect(nodeId);
      window.setTimeout(() => canvasRef.current?.centerOnNode(nodeId), 100);
    },
    [handleNodeSelect],
  );

  const handleCommunitySelect = useCallback(
    (communityId: string | null) => {
      setActiveCommunityId(communityId);
      setCommunityIsolate(false);
      syncUrl({ community: communityId });
    },
    [syncUrl],
  );

  if (!caseId) return <Navigate to="/" replace />;

  const isEmpty = !loading && entities.length === 0 && relations.length === 0;

  return (
    <>
      <Breadcrumbs
        items={[
          { label: "Cases", to: "/" },
          { label: caseView?.name ?? "…", to: `/cases/${caseId}` },
          { label: "Grafo" },
        ]}
        loading={!caseView}
      />

      <GraphToolbar
        searchQuery={searchQuery}
        searchResults={searchResults}
        viewMode={viewMode}
        subgraphDepth={subgraphDepth}
        focusEntityId={focusEntityId}
        onSearchChange={setSearchQuery}
        onSelectSearchResult={handleSelectSearchResult}
        onViewModeChange={handleViewModeChange}
        onDepthChange={(depth) => {
          setSubgraphDepth(depth);
          syncUrl({ depth });
        }}
        onFocusNeighborhood={handleFocusNeighborhood}
        onZoomIn={() => canvasRef.current?.zoomIn()}
        onZoomOut={() => canvasRef.current?.zoomOut()}
        onZoomFit={() => canvasRef.current?.zoomToFit()}
      />

      <GraphFilters
        entityTypeFilter={entityTypeFilter}
        relationKindFilter={relationKindFilter}
        reviewStatusFilter={reviewStatusFilter}
        nodeCount={graphData.nodes.length}
        linkCount={graphData.links.length}
        loading={loading || subgraphLoading}
        onToggleEntityType={(entityType) =>
          setEntityTypeFilter((current) => toggleSet(current, entityType))
        }
        onToggleRelationKind={(kind) =>
          setRelationKindFilter((current) => toggleSet(current, kind))
        }
        onToggleReviewStatus={(status) =>
          setReviewStatusFilter((current) => toggleSet(current, status))
        }
        onClearFilters={() => {
          setEntityTypeFilter(new Set());
          setRelationKindFilter(new Set());
          setReviewStatusFilter(new Set());
        }}
        onRefresh={() => {
          loadGraph();
          loadCommunities();
          if (viewMode === "focus" && focusEntityId) {
            loadSubgraph(focusEntityId, subgraphDepth);
          }
        }}
      />

      {loading && entities.length === 0 && relations.length === 0 && (
        <p className="text-slate-400">Carregando grafo…</p>
      )}

      {subgraphLoading && viewMode === "focus" && (
        <p className="mb-2 text-sm text-slate-400">Carregando subgrafo…</p>
      )}

      {error && <p className="mb-4 text-red-400">{error}</p>}

      {isEmpty && (
        <p className="mb-4 rounded-lg border border-slate-800 bg-slate-900/60 p-4 text-sm text-slate-400">
          Nenhuma entidade ou relação encontrada para este case. Execute os jobs{" "}
          <code className="text-cyan-300">extract_entities</code> e{" "}
          <code className="text-cyan-300">extract_relations</code> no pipeline.
        </p>
      )}

      {!isEmpty && fullGraph.nodes.length > LARGE_GRAPH_THRESHOLD && viewMode === "full" && (
        <p className="mb-4 rounded-lg border border-amber-900/50 bg-amber-950/30 p-3 text-sm text-amber-200">
          Grafo grande ({fullGraph.nodes.length} entidades). Use os filtros ou o modo foco
          para reduzir a visualização se a performance ficar lenta.
        </p>
      )}

      {!isEmpty && (
        <div className="flex flex-col gap-4 xl:flex-row">
          <CommunitiesPanel
            communities={communities}
            activeCommunityId={activeCommunityId}
            loading={communitiesLoading}
            isolateMode={communityIsolate}
            onSelect={handleCommunitySelect}
            onToggleIsolate={() => setCommunityIsolate((current) => !current)}
          />

          <div className="relative min-w-0 flex-1">
            <GraphCanvas
              ref={canvasRef}
              data={graphData}
              selectedNodeId={selectedNodeId}
              selectedLinkId={selectedLinkId}
              onNodeSelect={handleNodeSelect}
              onLinkSelect={handleLinkSelect}
            />
            <GraphLegend />
          </div>

          {selectedRelation ? (
            <RelationDetailPanel
              relation={selectedRelation}
              onClose={() => handleLinkSelect(null)}
              onSelectEntity={(entityId) => {
                handleLinkSelect(null);
                handleNodeSelect(entityId);
              }}
            />
          ) : (
            <EntityDetailPanel
              caseId={caseId}
              entityId={selectedNodeId}
              onClose={() => handleNodeSelect(null)}
              onFocusNeighborhood={
                selectedNodeId ? handleFocusNeighborhood : undefined
              }
            />
          )}
        </div>
      )}
    </>
  );
}
